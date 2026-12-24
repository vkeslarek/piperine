//! The plan of one body: everything computed once per body (design "From a body to a shape").
//! Pins come first, in this order: one `PARAM` pin per param, one `PORT` continuous pin per body
//! node, one `PRIVATE` continuous pin per potential branch (its flow unknown), and one `GLOBAL`
//! `TEMPERATURE` pin when the body reads `temperature()`. Terms follow the branches: a flow
//! branch has a `FLOW` term for its direct addends and a `DDT` term for its `ddt` addends; a
//! potential branch has the two `FLOW` terms of ABI §6.1, and a `DDT` term `{f, GROUND}` when it
//! has `ddt` addends. Inputs: one `LIMIT` per `limit` site, then one `STIM` per `ac_stim` site.
//!
//! Functions: `limit:<site>` per `limit` site, `stim:<k>` per `ac_stim` site, then `terms`,
//! which writes every term (ABI §6.2 keeps limits and terms apart), then `check:<p>` per param
//! with a `where`: it reads the params the condition names and writes the param's private `BIT`
//! pin `check:<p>`, a where condition (ABI `WHERE_CONDITION`, which the lowering writes as `HAS_CHECK`
//! on the check pin itself). The check pins are the last M1 pins of the shape; the discrete pins of
//! `digital.rs` (one per carrier) follow them. The shape is built through the authoring surface
//! (`ShapeBuilder`, see `authored.rs`). A function reads exactly
//! the cells of its dependency set in one order: continuous pins (nodes by
//! index, then private flows), `LIMIT` values, `STIM` values (the differentiable reads, one
//! tangent slot each, in that order), then params, the temperature pin and the ambients
//! (`STATIC`, then `TIME`, the readings of `is_static()` and `now()`: never a partial). A
//! `limit` function also reads its site's `LAST` and `AGE` and the ambient `STATIC`. Partials are
//! declared write by write, each against the differentiable reads of its own set, in read
//! order: the order the assembly folds `Σ g·x` in. In a build with gradients the terms, the inputs of the limits and the
//! crossings declare after them one partial against each real a request reads (`gradient`).

use std::collections::{BTreeMap, BTreeSet};

use crate::digital::{PlanDigital, ReactionPlan, TimerCause};
use crate::error::PlanError;
use crate::gradient::{BodyGradientReads, GradientPartials};
use crate::prepared::PreparedValues;
use piperine_abi::raw::{RawShape, SESSION_DEFAULT, ShapeField, GROUND, ShapeLayout, List, Str, WHOLE_ARRAY, aspect, leaf};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::specification::{ContinuousPinSpecification, DelayInterpolation, DiscretePinSpecification, FunctionSpecification, Linkage, Read, SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator, TermSpecification, Write};
use piperine_abi::shape::index::{TermIndex, WritePosition};
use piperine_ir::{ValueAnalysisKind, Body, EventSource, Branch, BranchKind, Dependencies, ValueEnvironment, Operator, IrOrigin, IrReal, Statement, DependencyTarget as Query, Terminal};

mod authored;
mod builder;
mod convolutions;
mod interface;
mod last_accepted;
mod observables;
mod outputs;

pub(crate) use authored::PlanShape;

use builder::BodyPlanBuilder;
pub use interface::{InterfaceDirection, InterfacePort};
pub use outputs::OutputSites;

const SESSION_VALUE: Str = Str::from_static("v");
const SESSION_KNOWN: Str = Str::from_static("known");
static SESSION_FIELDS: [ShapeField; 2] = [ShapeField { name: SESSION_VALUE, leaf: leaf::F64, offset: 0, count: 1 }, ShapeField { name: SESSION_KNOWN, leaf: leaf::BOOL, offset: 8, count: 1 }];

/// The layout of the pin of a session parameter: `{ v: F64 @0, known: BOOL @8 }`. The solver writes
/// the value and sets `known` when the host gave the parameter; an absent `OPTIONAL` pin is all zero,
/// so `known` is 0 and the read is `None`.
pub static SESSION_PARAMETER: ShapeLayout = ShapeLayout { size: 16, align: 8, fields: List::from_slice(&SESSION_FIELDS) };

/// A site with a history (a delay, a convolution, a last-accepted read), as its two terms are written.
pub(crate) struct HistorySite {
    /// The stem of the terms' names, `delay0`.
    name: String,
    /// The `file:line:col` of the site.
    origin: String,
    /// The end the output pin of the site is.
    output: TermEnd,
    /// The operator of the history term.
    operator: TermOperator,
    /// What the output term and the history term compute.
    planned: [PlanTerm; 2],
}

/// What one term of the shape computes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanTerm {
    /// A flow branch's direct addends, summed.
    Flow(u32),
    /// A branch's `ddt` addends, summed (negated on a potential branch, ABI §6.1).
    Charge(u32),
    /// A potential branch's `FLOW {plus, minus}` term: its private flow pin.
    Current(u32),
    /// A potential branch's `FLOW {f, GROUND}` term: the potential difference minus the sum of
    /// its direct addends. A switch branch's takes, per solve, the equation of the kind enabled
    /// in it (a potential source, the flow sum, or zero flow, §11 rule 2).
    Eq(u32),
    /// A derivative site's `FLOW {u, GROUND}` term, `u` being its rate pin `d<k>.rate` (ABI §6.1:
    /// the row `u - op(x) = 0`).
    DerivativeRate(u32),
    /// A derivative site's `DDT {u, GROUND}` term of value `-x`, `x` being the site's state; it
    /// names the site's `abstol` pin when the site has one.
    DerivativeState(u32),
    /// A delay site's `FLOW {u, GROUND}` term, `u` being its output pin `delay<k>.value` (ABI
    /// §6.1: the row `u - op(x) = 0`).
    DelayOutput(u32),
    /// A delay site's `DELAY {u, GROUND}` term of value `-x`, `x` being the site's input; its
    /// `TIME` is written by `terms` (`Target::DelayTime`) and its `max` is the pin
    /// `delay<k>.max`.
    DelayHistory(u32),
    /// A convolution site's `FLOW {u, GROUND}` term, `u` being its output pin `convolution<k>.value` (ABI
    /// §6.1: the row `u - op(x) = 0`).
    ConvolutionOutput(u32),
    /// A convolution site's `CONVOLUTION {u, GROUND}` term of value `-x`, `x` being the site's input; its
    /// kernel is written by the site's three kernel functions, its compaction tolerances are the pins
    /// `convolution<k>.reltol` and `convolution<k>.abstol` or the session's (ABI §6.1.1).
    ConvolutionHistory(u32),
    /// A last-accepted site's `FLOW {u, GROUND}` term, `u` being its output pin `last_accepted<k>.value` (ABI
    /// §6.1: the row `u - op(x) = 0`).
    LastAcceptedOutput(u32),
    /// A last-accepted site's `LAST_ACCEPTED {u, GROUND}` term of value `-x`, `x` being the site's input
    /// (ABI §6.1.2).
    LastAcceptedHistory(u32),
    /// The readout of observable `k` of the body, an explicit node the host reads (`BodyPlan::signal_term`): a `FLOW {GROUND, GROUND}`
    /// term, which adds to no row, of the value of the node.
    Signal(u32),
}

/// What a function computes: one walk of the `analog` block in one mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanMode {
    /// The function of `limit` site `k`: its `PROPOSED` and `LIMITED`.
    Limit(u32),
    /// The function of `ac_stim` site `k`: its `RE` and `IM`.
    Stimulus(u32),
    /// Every term of the body.
    Terms,
    /// The operating-point variables of the body that panic together (§21 rules 5 and 6, ABI §6.5): the value of each observable `let`, which the
    /// solver evaluates at an accepted solution only (ABI Annex D), never in a Newton iteration.
    OperatingPoint,
    /// The readout of every explicit node the host reads (`PlanTerm::Signal`), with the partials a small-signal analysis takes its
    /// phasor and its noise from: no term of it has a row, so no solve needs it (ABI §7.2).
    Signals,
    /// The history term of a site only the host reads (`OutputSites`): the site's input with its partials, and the time of a delay. It
    /// names no pin, so no solve needs it: the solver evaluates it at a solution and gives the output (ABI §6.1).
    Output(PlanTerm),
    /// The `where` of param `p`: its check pin.
    Check(u32),
    /// Drive `k`: the value of its carrier, or of its undelayed pin when it has an `after`.
    Drive(u32),
    /// Event `k`: a `Changed` event fires its event pin when the carrier changed and the guard
    /// holds; a guarded `Cross` event, when its watch fired and the guard holds.
    Event(u32),
    /// The `cross` event `k`: the value of its `CROSS` watch.
    Cross(u32),
    /// `bound_step` site `k`: the value of its `CAP` watch.
    Cap(u32),
    /// The `abstol` of derivative site `k`: its tolerance pin.
    DerivativeAbstol(u32),
    /// The densities of the noise sources: the strength of each, read only by a noise sweep. One function, so what the sources share
    /// of the block is computed once.
    Noise,
    /// The `max` of delay site `k`: its bound pin (`td` itself when the site gives none).
    DelayMaximum(u32),
    /// The second integral of the kernel of convolution site `k`, at the lag the solver asks for.
    ConvolutionKernel(u32),
    /// The steady gain of the kernel of convolution site `k`.
    ConvolutionSteady(u32),
    /// The frequency response of the kernel of convolution site `k`, at the analysis frequency.
    ConvolutionResponse(u32),
    /// The compaction tolerances of convolution site `k` that it gives: its tolerance pins.
    ConvolutionTolerances(u32),
    /// The `ttol` of `cross` event `k`: its tolerance pin.
    Ttol(u32),
    /// The `etol` of `cross` event `k`: its tolerance pin.
    Etol(u32),
    /// The values that params alone give, computed once per change of them (`PreparedValues`): the pin `prepared:values`.
    Prepared,
    /// The `changed` event of drive `k`'s undelayed pin.
    DelayedEvent(u32),
    /// The `changed` event of `cause`, which the time of `at` event `event` reads: it fires
    /// that timer's arming reaction (ABI §8.5).
    Rearm {
        /// The `at` event to re-arm.
        event: u32,
        /// What changes.
        cause: TimerCause,
    },
}

impl PlanMode {
    /// Whether a function of this mode is a function of the digital half (a definition, an event head, the event of a
    /// delayed drive or the re-arming of a timer), which the engine orders and calls.
    pub fn is_digital(self) -> bool {
        matches!(self, PlanMode::Drive(_) | PlanMode::Event(_) | PlanMode::DelayedEvent(_) | PlanMode::Rearm { .. })
    }

    /// Whether a function of this mode is evaluated at a solution alone, never in a Newton iteration: a `limit` read there
    /// is its input (§14.7.4, §18), so the function reads no `limit` site and evaluates the input in its place.
    pub fn is_at_solution(self) -> bool {
        matches!(self, PlanMode::Noise | PlanMode::OperatingPoint | PlanMode::Signals)
    }

    /// Whether a function of this mode reads the values the host observes, which the statements of `Body::observation` bind after
    /// those of the `analog` block.
    pub fn is_observation(self) -> bool {
        matches!(self, PlanMode::OperatingPoint | PlanMode::Signals | PlanMode::Output(_))
    }

    /// Whether a function of this mode reads the prepared values of its body: the analog functions an analysis evaluates at a
    /// solution or in an iteration. The functions of the parameter cone (a check, a tolerance, a bound) run as seldom as the
    /// values change and compute what they need.
    pub fn reads_prepared(self) -> bool {
        matches!(
            self,
            PlanMode::Limit(_) | PlanMode::Stimulus(_) | PlanMode::Terms | PlanMode::OperatingPoint | PlanMode::Signals | PlanMode::Output(_) | PlanMode::Cap(_) | PlanMode::Noise | PlanMode::ConvolutionKernel(_) | PlanMode::ConvolutionSteady(_) | PlanMode::ConvolutionResponse(_)
        )
    }
}

/// Where a read of a function comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlanSource {
    /// A body node's pin.
    Node(u32),
    /// A potential branch's private flow pin.
    BranchFlow(u32),
    /// A derivative site's rate pin `d<k>.rate` (ABI §6.1's private pin `u`): a continuous
    /// unknown that is 0 in an equilibrium solve.
    Derivative(u32),
    /// A delay site's output pin `delay<k>.value` (ABI §6.1's private pin `u`): a continuous
    /// unknown that is `x` in an equilibrium solve.
    Delay(u32),
    /// A convolution site's output pin `convolution<k>.value` (ABI §6.1's private pin `u`): a continuous
    /// unknown that is `steady·x` in an equilibrium solve.
    Convolution(u32),
    /// A last-accepted site's output pin `last_accepted<k>.value` (ABI §6.1's private pin `u`): a continuous
    /// unknown that is the value the site's input had at the last accepted solution.
    LastAccepted(u32),
    /// A `limit` site's input `VALUE`.
    LimitValue(u32),
    /// An `ac_stim` site's input `VALUE`.
    StimulusValue(u32),
    /// A noise source's input `VALUE`: 0 in every solve, the source's input in a noise sweep
    /// (ABI §6.2, ABI §6.3).
    NoiseValue(u32),
    /// The value of a parameter's pin.
    Param(u32),
    /// The `PREVIOUS` of a param's pin: its bytes before the host's most recent `set` of it
    /// (`p.prev()`, §5.3.1). Between `Param` and `ParamChanged`, as a carrier's three reads are.
    ParamPrevious(u32),
    /// The `CHANGED` byte of a param's pin: the event function of `p.changed()` reads it.
    ParamChanged(u32),
    /// The `VALUE` of a carrier's pin.
    Carrier(u32),
    /// The `VALUE` of a resolved carrier's others pin: what the other drives of its net resolve to (`s.others()`).
    Others(u32),
    /// The `PREVIOUS` of a carrier's pin: its bytes before its most recent change (ABI §7.1,
    /// msl-digital A7). Between `Carrier` and `CarrierChanged`, so a function that reads all
    /// three of one carrier reads `[VALUE, PREVIOUS, CHANGED]`, the order of the aspects of ABI §7.1.
    CarrierPrevious(u32),
    /// The `CHANGED` byte of a carrier's pin.
    CarrierChanged(u32),
    /// The `VALUE` of drive `k`'s undelayed pin.
    Delayed(u32),
    /// The `CHANGED` byte of drive `k`'s undelayed pin.
    DelayedChanged(u32),
    /// The `CHANGED` byte of the pin the watch of guarded `cross` event `k` fires.
    Crossed(u32),
    /// The `CHANGED` byte of the pin the timer of guarded `at` event `k` fires.
    Timer(u32),
    /// The time the timer of `at` event `k` last fired for (`PlanPins::reached`): its arming reaction reads it.
    Reached(u32),
    /// The value of the global temperature pin.
    Temperature,
    /// Whether the run set its temperature: a `bool`, the `GLOBAL` pin the body reads beside `Temperature`.
    TemperatureGiven,
    /// The ambient minimum conductance.
    Gmin,
    /// The ambient source scale.
    SourceScale,
    /// The `LAST` input of a `limit` site.
    LimitLast(u32),
    /// The `AGE` input of a `limit` site.
    LimitAge(u32),
    /// The ambient `STATIC`: an equilibrium solve, or an instant of one (ABI §7.1).
    Static,
    /// The ambient `TIME`: the time of the solve or of the instant (ABI §7.1).
    Time,
    /// The `VALUE` of the `GLOBAL` `RESOLUTION` pin: the seconds of a tick (§15 T1).
    Resolution,
    /// The `KERNEL_LAG` of the `CONVOLUTION` term at this index of the shape: the lag the solver asks the
    /// kernel at (ABI §7.1).
    KernelLag(u32),
    /// The ambient `FREQ`: the analysis frequency, 0 outside an AC analysis (ABI §7.1).
    Frequency,
    /// The `GLOBAL` pin of an analysis kind: whether the running analysis is of this kind.
    Analysis(ValueAnalysisKind),
    /// The `CHANGED` byte of the event pin of event `k`: whether the event fired in this
    /// microstep (`Expr::Fired`, ABI §7.1).
    Fired(u32),
    /// The `CHANGED` byte of the `GLOBAL` `SETTLE` pin: whether the settle phase of this
    /// instant is running (§15 step 4). The event function of each `settle` event reads it
    /// (§13 rule 17).
    Settle,
    /// The `VALUE` of the `GLOBAL NAMED` pin of session parameter `k`: an `Option<f64>`, known
    /// when the host gave the parameter. Discrete, constant during an analysis (§14.4.1).
    SessionParameter(u32),
    /// An array carrier read whole, or at a run-time element, whatever the part (`x`, `x[i]`, `x[i].prev()`,
    /// `x[i].changed()`): the `ArrayView` over the pin, which serves every part of every element. A reaction's read, or
    /// a discrete function's (a definition `q = mem[at]`, ABI §7.1); the read names the pin with `element` `WHOLE_ARRAY`. The
    /// `analog` block reads constant elements only (the elaborator spells a run-time one out).
    Whole(u32),
    /// One constant element of an array carrier: `(carrier, element, aspect)`, the aspect one of
    /// `aspect::DISCRETE_PIN_VALUE`, `DISCRETE_PIN_PREVIOUS` or `DISCRETE_PIN_CHANGED`: a read naming the element.
    Element(u32, u64, u32),
    /// The private pin of the prepared values (`PreparedValues`). It comes after every read a dependency gives, so after what a
    /// function that finds a fault held computes the values from; what a `limit` site adds of its own (`LAST`, `AGE`) follows it.
    Prepared,
}

impl PlanSource {
    /// The element this read names: `WHOLE_ARRAY` for a whole array read, the element for a
    /// constant element read, 0 for every other read (ABI §7.1).
    pub fn element(self) -> u64 {
        match self {
            PlanSource::Whole(..) => WHOLE_ARRAY,
            PlanSource::Element(_, element, _) => element,
            _ => 0,
        }
    }

    /// A continuous pin: read as 0 by the affine rule.
    pub fn is_pin(self) -> bool {
        matches!(self, PlanSource::Node(_) | PlanSource::BranchFlow(_) | PlanSource::Derivative(_) | PlanSource::Delay(_) | PlanSource::Convolution(_) | PlanSource::LastAccepted(_))
    }

    /// A read the walk carries a tangent for.
    pub fn is_differentiable(self) -> bool {
        matches!(self, PlanSource::Node(_) | PlanSource::BranchFlow(_) | PlanSource::Derivative(_) | PlanSource::Delay(_) | PlanSource::Convolution(_) | PlanSource::LastAccepted(_) | PlanSource::LimitValue(_) | PlanSource::StimulusValue(_) | PlanSource::NoiseValue(_))
    }
}

/// What a write of a function is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanTarget {
    /// A term of the body's shape.
    Term(PlanTerm),
    /// The `PROPOSED` input of a `limit` site.
    Proposed(u32),
    /// The `LIMITED` input of a `limit` site.
    Limited(u32),
    /// The real input of an `ac_stim` site.
    StimulusReal(u32),
    /// The imaginary input of an `ac_stim` site.
    StimulusImaginary(u32),
    /// The check pin of param `p`.
    Check(u32),
    /// The `VALUE` of a carrier's pin.
    Carrier(u32),
    /// The `VALUE` of a resolved carrier's drive pin: the body's own drive, whose `driving` byte the write sets.
    ResolvedDrive(u32),
    /// The event pin of event `k`.
    EventPin(u32),
    /// Drive `k`'s undelayed pin.
    Delayed(u32),
    /// The pin drive `k` of one element of an array carrier writes (`PlanPins::element_drives`).
    ElementDrive(u32),
    /// The event pin of the `changed` event of drive `k`'s undelayed pin.
    DelayedEventPin(u32),
    /// The `CROSS` watch of event `k`.
    Watch(u32),
    /// The pin the timer of guarded `at` event `k` fires (a statement of its arming reaction).
    Timer(u32),
    /// The pin of the time the timer of `at` event `k` last fired for (a statement of its arming reaction).
    Reached(u32),
    /// The event pin of the `changed` event of `cause` that re-arms `at` event `event`.
    Rearm {
        /// The `at` event to re-arm.
        event: u32,
        /// What changes.
        cause: TimerCause,
    },
    /// The `CAP` watch of `bound_step` site `k`.
    Cap(u32),
    /// The `ttol` pin of `cross` event `k`.
    Ttol(u32),
    /// The `etol` pin of `cross` event `k`.
    Etol(u32),
    /// The `abstol` pin of derivative site `k`.
    DerivativeAbstol(u32),
    /// The `PSD` of noise source `k`'s input.
    NoiseDensity(u32),
    /// The `TRACE` watch of trace site `k` (a write of `terms`).
    Trace(u32),
    /// The `TIME` of the `DELAY` term of delay site `k` (a write of `terms`).
    DelayTime(u32),
    /// The `max` pin of delay site `k`.
    DelayMaximum(u32),
    /// The second integral of the kernel of convolution site `k` (`KERNEL_VALUE` of its `CONVOLUTION` term).
    KernelValue(u32),
    /// The steady gain of the kernel of convolution site `k` (`STEADY_GAIN` of its `CONVOLUTION` term).
    SteadyGain(u32),
    /// The frequency response of the kernel of convolution site `k` (`RESPONSE` of its `CONVOLUTION` term).
    Response(u32),
    /// The `reltol` pin of convolution site `k`.
    ConvolutionRelativeTolerance(u32),
    /// The `abstol` pin of convolution site `k`.
    ConvolutionAbsoluteTolerance(u32),
    /// The `RECORD` pin of stream `s` (a statement of a reaction that emits).
    Record(u32),
    /// The operating-point variable of observable `k` of the body (`Body::observables`; a write of `operating_point`).
    OperatingPointVariable(u32),
    /// The private pin of the prepared values.
    Prepared,
}

/// What one function of the shape computes, entry by entry parallel to the shape.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionPlan {
    /// What the function computes.
    pub mode: PlanMode,
    /// Parallel to the function's reads.
    pub reads: Vec<PlanSource>,
    /// The differentiable reads: the leading `slots` entries of `reads`.
    pub slots: usize,
    /// Parallel to the function's writes.
    pub writes: Vec<PlanTarget>,
    /// `(write, slot)`, parallel to the function's partials.
    pub partials: Vec<(usize, usize)>,
    /// Per write: a `FLOW` term affine in the node potentials.
    pub affine: Vec<bool>,
    /// The partials against the reads of a gradient request, which follow `partials` in the shape: grouped by read, then by the
    /// real of it, each group in the order of the writes. None in a build with no request.
    pub read_partials: Vec<ReadPartial>,
}

/// A partial against one real of a param, of a carrier or of the time (ABI §7.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadPartial {
    /// The write, by its place in the function's writes.
    pub write: usize,
    /// The read, by its place in the function's reads.
    pub read: usize,
    /// The byte of the read's value the real starts at.
    pub byte: u32,
}

/// A set of reads, kept in read order by `Source`'s order.
#[derive(Clone, Debug, Default)]
pub(crate) struct ReadSet(pub(crate) BTreeSet<PlanSource>);

impl ReadSet {
    /// Builds an ordered read set from the dependencies of a target.
    pub(crate) fn of(deps: &Dependencies) -> ReadSet {
        let mut set = ReadSet::default();
        set.add(deps);
        set
    }

    /// Adds the sources named by the dependencies to this read set.
    fn add(&mut self, deps: &Dependencies) {
        self.0.extend(deps.nodes.iter().map(|i| PlanSource::Node(*i)));
        self.0.extend(deps.limits.iter().map(|i| PlanSource::LimitValue(*i)));
        self.0.extend(deps.stimuli.iter().map(|i| PlanSource::StimulusValue(*i)));
        self.0.extend(deps.params.iter().map(|i| PlanSource::Param(*i)));
        self.0.extend(deps.environment.iter().filter_map(|e| match e {
            ValueEnvironment::Temperature => Some(PlanSource::Temperature),
            ValueEnvironment::TemperatureGiven => Some(PlanSource::TemperatureGiven),
            ValueEnvironment::Gmin => Some(PlanSource::Gmin),
            ValueEnvironment::SourceScale => Some(PlanSource::SourceScale),
            // ambient reads (ABI §7.1): `check()` lets only `terms`, `cross:*` and reactions
            // hold them, the readers ABI §7.1 gives `TIME` and `STATIC`
            ValueEnvironment::Time => Some(PlanSource::Time),
            ValueEnvironment::Static => Some(PlanSource::Static),
            ValueEnvironment::Frequency => Some(PlanSource::Frequency),
            ValueEnvironment::Analysis(kind) => Some(PlanSource::Analysis(*kind)),
        }));
    }

    /// Adds every source `other` reads to this set.
    pub(crate) fn union(&mut self, other: &ReadSet) {
        self.0.extend(other.0.iter().copied());
    }

    /// The differentiable reads that flow into `target` (`Body::partial_dependencies`): the reads a write of it takes a partial
    /// against. A function still reads all of `ReadSet::target`.
    pub(crate) fn partials(body: Body<'_>, target: Query) -> ReadSet {
        let flowing = body.partial_dependencies(target);
        let mut set = ReadSet::of(&flowing);
        set.0.extend(body.partial_flow_reads(target).into_iter().map(PlanSource::BranchFlow));
        set.0.extend(body.partial_derivative_reads(target).into_iter().map(PlanSource::Derivative));
        set.0.extend(flowing.delays.iter().map(|k| PlanSource::Delay(*k)));
        set.0.extend(flowing.convolutions.iter().map(|k| PlanSource::Convolution(*k)));
        set.0.extend(flowing.last_accepted.iter().map(|k| PlanSource::LastAccepted(*k)));
        set.0.extend(flowing.noise_sources.iter().map(|k| PlanSource::NoiseValue(*k)));
        set
    }

    /// The whole dependency set of `target`: its `Dependencies`, the carriers it reads, the flows of
    /// potential branches it reads (`i(a, b)`, msl-digital A5: the branch's private flow pin, a
    /// differentiable read) and the carriers whose previous value it reads (`c.prev()`, A7).
    pub(crate) fn target(body: Body<'_>, target: Query) -> ReadSet {
        let mut set = ReadSet::of(&body.dependencies(target));
        let carrier = |c: u32, plain: PlanSource| {
            if body.carriers().get(c as usize).is_some_and(|x| x.count.is_some()) { PlanSource::Whole(c) } else { plain }
        };
        set.0.extend(body.carrier_reads(target).into_iter().map(|c| carrier(c, PlanSource::Carrier(c))));
        set.0.extend(body.flow_reads(target).into_iter().map(PlanSource::BranchFlow));
        set.0.extend(body.others_reads(target).into_iter().map(PlanSource::Others));
        set.0.extend(body.previous_reads(target).into_iter().map(|c| carrier(c, PlanSource::CarrierPrevious(c))));
        set.0.extend(body.whole_changed_reads(target).into_iter().map(PlanSource::Whole));
        set.0.extend(body.element_reads(target).into_iter().map(|(c, k)| PlanSource::Element(c, k, aspect::DISCRETE_PIN_VALUE)));
        set.0.extend(body.element_previous_reads(target).into_iter().map(|(c, k)| PlanSource::Element(c, k, aspect::DISCRETE_PIN_PREVIOUS)));
        set.0.extend(body.element_changed_reads(target).into_iter().map(|(c, k)| PlanSource::Element(c, k, aspect::DISCRETE_PIN_CHANGED)));
        set.0.extend(body.fired_reads(target).into_iter().map(PlanSource::Fired));
        set.0.extend(body.derivative_reads(target).into_iter().map(PlanSource::Derivative));
        set.0.extend(body.delay_reads(target).into_iter().map(PlanSource::Delay));
        set.0.extend(body.convolution_reads(target).into_iter().map(PlanSource::Convolution));
        set.0.extend(body.last_accepted_reads(target).into_iter().map(PlanSource::LastAccepted));
        // A noise source's input is read by the analog evaluation alone (ABI §7.1): a check, an
        // event, a drive or a reaction reads 0 there, which is the value at every accepted solution.
        if matches!(target, Query::Flow(_) | Query::Charge(_) | Query::Limit(_) | Query::Stimulus(_) | Query::Derivative(_) | Query::DelayInput(_) | Query::DelayTime(_) | Query::DelayMaximum(_) | Query::ConvolutionInput(_) | Query::LastAcceptedInput(_) | Query::NoiseDensity(_) | Query::Trace(_) | Query::BoundStep(_) | Query::Observable(_) | Query::Fault) {
            set.0.extend(body.noise_reads(target).into_iter().map(PlanSource::NoiseValue));
        }
        set.0.extend(body.session_parameter_reads(target).into_iter().map(PlanSource::SessionParameter));
        set.0.extend(body.param_previous_reads(target).into_iter().map(PlanSource::ParamPrevious));
        set
    }
}

/// What a branch receives from the `analog` block, where it was first written, and where its
/// first whole `ddt` was written (the origin of its `charge` term).
#[derive(Clone, Debug, Default)]
struct PlanReceived {
    direct: bool,
    ddt: bool,
    origin: Option<IrOrigin>,
    ddt_origin: Option<IrOrigin>,
    /// The tolerance of the sum of its `ddt` addends: the smallest they give; `None` once one takes the session's.
    ddt_abstol: Option<IrReal>,
}

/// The pin indices of a body's shape.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanPins {
    /// The first body-node pin; param `i` is pin `i`.
    pub nodes: u32,
    /// The private flow pin of each branch; `None` for a flow branch.
    pub branches: Vec<Option<u32>>,
    /// The rate pin `d<k>.rate` of each derivative site, after the branch flow pins.
    pub derivatives: Vec<u32>,
    /// The output pin `delay<k>.value` of each delay site, after the derivative rate pins.
    pub delays: Vec<u32>,
    /// The global temperature pin, when the body reads it.
    pub temperature: Option<u32>,
    /// The `GLOBAL` `BIT` pin saying whether the run set its temperature, after the temperature pin.
    pub temperature_given: Option<u32>,
    /// The `GLOBAL` pin of each analysis kind the body reads, in `ValueAnalysisKind` order, after the
    /// temperature pin.
    pub analysis: Vec<(ValueAnalysisKind, u32)>,
    /// The private check pin of each param with a `where`, after every other M1 pin.
    pub checks: Vec<Option<u32>>,
    /// The pin of carrier 0; carrier `i` is pin `carriers + i`, after every M1 pin.
    pub carriers: u32,
    /// The event pin of each event of the body, after the carrier pins.
    pub events: Vec<u32>,
    /// Per event, the pin its `CROSS` watch fires when it is a guarded `cross`, after the event
    /// pins; `None` for every other event (an unguarded watch fires the event pin itself).
    pub crossed: Vec<Option<u32>>,
    /// Per event, the index of its `CROSS` watch; `None` for a `Changed` event.
    pub watches: Vec<Option<u32>>,
    /// The two pins of each drive with an `after`, after the event pins; `None` for a drive
    /// without one.
    pub delayed: Vec<Option<DelayedPins>>,
    /// Per event, the private event pin `at:<k>` its timer fires when it is a guarded `at`,
    /// after the delayed pins; `None` for every other event (an unguarded timer fires the event
    /// pin itself).
    pub timers: Vec<Option<u32>>,
    /// The `GLOBAL` `START` pin, after the timer pins, when the body has an `at` event: every
    /// timer is armed at the first instant (ABI §8.5).
    pub start: Option<u32>,
    /// Per event, `(cause, pin)` for each carrier, element and param the time of an `at` event reads: the event
    /// pin `at:<k>.<name>` its `changed` event fires, after the `START` pin.
    pub rearms: Vec<Vec<(TimerCause, u32)>>,
    /// Per event, the private `F64` pin `at:<k>:reached` of an `at` whose time reads a carrier or a param, after every pin but the prepared
    /// one: the time its timer last fired for. A time is armed once (§13 rule 4), and the arming reaction knows from it whether the
    /// time of the instant is one the timer fired for already. `None` for every other event: a time that nothing moves is armed at
    /// the start alone.
    pub reached: Vec<Option<u32>>,
    /// The `GLOBAL` `RESOLUTION` pin, after the pins of `reached`, when the body has one of them.
    pub resolution: Option<u32>,
    /// The `RECORD` pin of each stream of the body, in stream order, after the re-arming pins.
    pub records: Vec<u32>,
    /// Per event, the `ttol` and `etol` pins of its `cross` (`ttol:<k>`, `etol:<k>`), after the
    /// record pins; `None` for a tolerance the event does not give.
    pub tolerances: Vec<(Option<u32>, Option<u32>)>,
    /// The `CAP` watch of each `bound_step` site, as `(site, watch)`, after the `CROSS` watches.
    pub caps: Vec<(u32, u32)>,
    /// The private `abstol` pin `d<k>.abstol` of each derivative site that gives one, after the
    /// tolerance pins; `None` for a site with the default tolerance.
    pub derivative_abstols: Vec<Option<u32>>,
    /// The private pin `b<k>.charge.abstol` of each branch whose `ddt` addends give a tolerance, after the derivative abstol
    /// pins; `None` for a branch with the default tolerance. Its initial value is the tolerance: nothing writes it.
    pub charge_abstols: Vec<Option<u32>>,
    /// The private `F64` pin `delay<k>.max` of each delay site, after the branch tolerance pins.
    pub delay_maxima: Vec<u32>,
    /// The output pin `convolution<k>.value` of each convolution site, after the delay output pins.
    pub convolutions: Vec<u32>,
    /// Per convolution site, its private `F64` pins `convolution<k>.reltol` and `convolution<k>.abstol`, after
    /// the delay `max` pins; `None` for a tolerance the site does not give.
    pub convolution_tolerances: Vec<(Option<u32>, Option<u32>)>,
    /// The output pin `last_accepted<k>.value` of each last-accepted site, after the convolution output pins.
    pub last_accepted: Vec<u32>,
    /// The `GLOBAL` `SETTLE` pin, after the delay `max` pins, when the body has a `settle`
    /// event (§13 rule 17): the engine fires it in the settle phase (§15 step 4).
    pub settle: Option<u32>,
    /// The `PORT` pin `drive:<carrier>[<element>]` of each drive of one element of an array carrier, after the `SETTLE`
    /// pin; `None` for any other drive. It is bound to that element of the array net by a window (ABI §5.1: a
    /// function writes one element through a scalar pin).
    pub element_drives: Vec<Option<u32>>,
    /// The drive pin and the others pin of each carrier of a resolved nature, parallel to the carriers, after the element
    /// drive pins; `None` for any other carrier.
    pub resolved: Vec<Option<ResolvedPins>>,
    /// The `TRACE` watch of each trace site, or the one log of them all (`TraceLog`), after the `CAP` watches.
    pub traces: Vec<u32>,
    /// The `GLOBAL NAMED` pin of each session parameter the body reads, named the parameter,
    /// after every pin but those of `reached`, the resolution and the prepared one.
    pub session_parameters: Vec<u32>,
    /// The private pin `prepared:values` of the values params alone give, after every other pin; `None` for a body that
    /// prepares none.
    pub prepared: Option<u32>,
    /// The history sites only the host reads, which have no output pin.
    pub outputs: OutputSites,
    /// The position in the shape of the history term of each of them, by the read of its output.
    pub output_terms: BTreeMap<PlanSource, u32>,
}

/// The pins a carrier of a resolved nature has besides its value pin (`PlanPins::carrier`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedPins {
    /// `<carrier>.drive`: the body's own drive, in the drive layout of the driven type (`RELAX`); `None` for a carrier the
    /// body only reads, which has no driven type.
    pub drive: Option<u32>,
    /// `<carrier>.others`: what the other drives resolve to, when the body calls `others()`.
    pub others: Option<u32>,
}

/// The pins of a drive with `after`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelayedPins {
    /// `drive:<carrier>.now`: the undelayed value, in the carrier's layout.
    pub value: u32,
    /// `drive:<carrier>.changed`: the event pin fired when `value` changes.
    pub event: u32,
}

impl PlanPins {
    /// The pin of body node `i`.
    pub fn node(&self, i: u32) -> u32 {
        self.nodes + i
    }

    /// The pin of carrier `i`.
    pub fn carrier(&self, i: u32) -> u32 {
        self.carriers + i
    }

    /// The drive pin of resolved carrier `i`; `GROUND` for a carrier that is not resolved or that the body does not drive.
    pub fn resolved_drive(&self, i: u32) -> u32 {
        self.resolved.get(i as usize).copied().flatten().and_then(|pins| pins.drive).unwrap_or(GROUND)
    }

    /// The others pin of resolved carrier `i`; `GROUND` when the carrier is not resolved or its body never calls `others()`.
    pub fn others(&self, i: u32) -> u32 {
        self.resolved.get(i as usize).copied().flatten().and_then(|pins| pins.others).unwrap_or(GROUND)
    }

    /// The pins of drive `k`; `None` for a drive without `after` or out of range.
    pub fn delayed(&self, k: u32) -> Option<DelayedPins> {
        self.delayed.get(k as usize).copied().flatten()
    }

    /// The pin the timer of guarded `at` event `k` fires; `GROUND` for any other event.
    pub fn timer(&self, k: u32) -> u32 {
        self.timers.get(k as usize).copied().flatten().unwrap_or(GROUND)
    }

    /// The pin of the time the timer of `at` event `k` last fired for; `GROUND` for any other event and for an `at` nothing re-arms.
    pub fn reached(&self, k: u32) -> u32 {
        self.reached.get(k as usize).copied().flatten().unwrap_or(GROUND)
    }

    /// The event pin of the `changed` event of `cause` that re-arms `at` event `event`;
    /// `GROUND` when there is none.
    pub fn rearm(&self, event: u32, cause: TimerCause) -> u32 {
        self.rearms.get(event as usize).and_then(|r| r.iter().find(|(held, _)| *held == cause)).map_or(GROUND, |(_, p)| *p)
    }

    /// The `CAP` watch of `bound_step` site `k`; `GROUND` for a site the body does not have.
    pub fn cap(&self, k: u32) -> u32 {
        self.caps.iter().find(|(site, _)| *site == k).map_or(GROUND, |(_, watch)| *watch)
    }

    /// The rate pin of derivative site `k`; `GROUND` for a site the body does not have.
    pub fn derivative(&self, k: u32) -> u32 {
        self.derivatives.get(k as usize).copied().unwrap_or(GROUND)
    }

    /// `TRACE` watch `k`: that of trace site `k`, or the log at 0; `GROUND` for a watch the body does not have.
    pub fn trace(&self, k: u32) -> u32 {
        self.traces.get(k as usize).copied().unwrap_or(GROUND)
    }

    /// The pin of session parameter `k`; `GROUND` for a parameter the body does not have.
    pub fn session_parameter(&self, k: u32) -> u32 {
        self.session_parameters.get(k as usize).copied().unwrap_or(GROUND)
    }

    /// The output pin of delay site `k`; `GROUND` for a site the body does not have.
    pub fn delay(&self, k: u32) -> u32 {
        self.delays.get(k as usize).copied().unwrap_or(GROUND)
    }

    /// The `max` pin of delay site `k`; `SESSION_DEFAULT` for a site the body does not have.
    pub fn delay_maximum(&self, k: u32) -> u32 {
        self.delay_maxima.get(k as usize).copied().unwrap_or(SESSION_DEFAULT)
    }

    /// The pin drive `k` of one element writes; `GROUND` for a drive of a whole carrier.
    pub fn element_drive(&self, k: u32) -> u32 {
        self.element_drives.get(k as usize).copied().flatten().unwrap_or(GROUND)
    }

    /// The output pin of convolution site `k`; `GROUND` out of range.
    pub fn convolution(&self, k: u32) -> u32 {
        self.convolutions.get(k as usize).copied().unwrap_or(GROUND)
    }

    /// The output pin of last-accepted site `k`; `GROUND` out of range.
    pub fn last_accepted(&self, k: u32) -> u32 {
        self.last_accepted.get(k as usize).copied().unwrap_or(GROUND)
    }

    /// The `reltol` pin of convolution site `k`; `SESSION_DEFAULT` when it gives none.
    pub fn convolution_relative_tolerance(&self, k: u32) -> u32 {
        self.convolution_tolerances.get(k as usize).and_then(|t| t.0).unwrap_or(SESSION_DEFAULT)
    }

    /// The `abstol` pin of convolution site `k`; `SESSION_DEFAULT` when it gives none.
    pub fn convolution_absolute_tolerance(&self, k: u32) -> u32 {
        self.convolution_tolerances.get(k as usize).and_then(|t| t.1).unwrap_or(SESSION_DEFAULT)
    }

    /// The `abstol` pin of derivative site `k`; `SESSION_DEFAULT` when it has none.
    pub fn derivative_abstol(&self, k: u32) -> u32 {
        self.derivative_abstols.get(k as usize).copied().flatten().unwrap_or(SESSION_DEFAULT)
    }

    /// The tolerance pin of the `ddt` addends of branch `b`; `SESSION_DEFAULT` when they give none.
    pub fn charge_abstol(&self, b: u32) -> u32 {
        self.charge_abstols.get(b as usize).copied().flatten().unwrap_or(SESSION_DEFAULT)
    }

    /// The `ttol` pin of `cross` event `k`; `GROUND` when it has none.
    pub fn ttol(&self, k: u32) -> u32 {
        self.tolerances.get(k as usize).and_then(|t| t.0).unwrap_or(GROUND)
    }

    /// The `etol` pin of `cross` event `k`; `GROUND` when it has none.
    pub fn etol(&self, k: u32) -> u32 {
        self.tolerances.get(k as usize).and_then(|t| t.1).unwrap_or(GROUND)
    }

    /// The `RECORD` pin of stream `s`; `GROUND` out of range.
    pub fn record(&self, s: u32) -> u32 {
        self.records.get(s as usize).copied().unwrap_or(GROUND)
    }

    /// The pin a term end of `body` names: a node's pin, or `GROUND`; an own terminal is the body's error.
    pub fn terminal(&self, body: Body<'_>, t: Terminal) -> Result<u32, PlanError> {
        match t {
            Terminal::Node(i) => Ok(self.node(i)),
            Terminal::Ground => Ok(GROUND),
            Terminal::Own(_) => Err(PlanError::new(body.name(), "an own terminal belongs in a child's node slot only".to_string())),
        }
    }
}

/// Everything computed once per body: the shape and what each of its entries means.
#[derive(Debug)]
pub struct BodyPlan {
    /// The frozen shape: the present layout, and which row of its table each present pin was.
    shape: SharedShape,
    /// The builder calls the shape was made of, which the printer prints.
    builder: ShapeBuilder,
    /// What each function of the shape computes, in the shape's order.
    functions: Vec<FunctionPlan>,
    /// What each reaction of the shape does, in the shape's order.
    reactions: Vec<ReactionPlan>,
    /// The values params alone give, which the analog functions read from one pin.
    prepared: PreparedValues,
    /// The position and direction of each port of an external body's interface, in port order; empty for every other body.
    ports: Vec<InterfacePort>,
}

impl BodyPlan {
    /// The bytes of an `f64` the pin holds: a NaN is always the library's own, `f64::NAN` (`0x7ff8..`), so the plan and the
    /// generated library agree on the bits of a param that folded to NaN (`0.0 / 0.0` folds to `0xfff8..`).
    fn real_bytes(value: f64) -> Vec<u8> {
        if value.is_nan() { f64::NAN.to_le_bytes().to_vec() } else { value.to_le_bytes().to_vec() }
    }

    /// Plans `body`, or names what it holds that has no layout.
    pub fn build(body: Body<'_>) -> Result<BodyPlan, PlanError> {
        Self::differentiated(body, &BodyGradientReads::default())
    }

    /// [`BodyPlan::build`] for a build with gradients: the terms, the inputs of the limits and the crossings declare partials against
    /// `reads` too, and nothing that reads one of its params is prepared. With no read it is `build`. A read whose derivative the
    /// body loses on the way is refused by name.
    pub fn differentiated(body: Body<'_>, reads: &BodyGradientReads) -> Result<BodyPlan, PlanError> {
        BodyPlanBuilder::new(body, reads)?.build()
    }

    /// The `file:line:col` text of `origin`, as a shape names where a pin, term or function comes from.
    fn origin_text(origin: &IrOrigin) -> String {
        format!("{}:{}:{}", origin.file, origin.line, origin.column)
    }

    /// One private output pin per delay site, after the rate pins (ABI §6.1); `GROUND` for one of `outputs`.
    fn delay_pins(s: &mut PlanShape, body: Body<'_>, outputs: &OutputSites) -> Vec<u32> {
        body
            .delays()
            .iter()
            .enumerate()
            .map(|(k, site)| {
                if outputs.holds(PlanSource::Delay(k as u32)) {
                    return GROUND;
                }
                let at = Self::origin_text(&site.origin);
                s.continuous_pin(ContinuousPinSpecification::new(&format!("delay{k}.value"), Linkage::private()).origin(&at))
            })
            .collect()
    }

    /// Delay sites: the output term `u` and the history term `-x` that carries `TIME` and `max`, after the derivative terms.
    fn delay_terms(s: &mut PlanShape, body: Body<'_>, pins: &PlanPins, terms: &mut Vec<PlanTerm>) {
        for (k, site) in body.delays().iter().enumerate() {
            let k = k as u32;
            let maximum = s.tolerance(pins.delay_maximum(k));
            let interpolation = Self::delay_interpolation(site.interpolation);
            let pair = HistorySite {
                name: format!("delay{k}"),
                origin: Self::origin_text(&site.origin),
                output: s.term_end(pins.delay(k)),
                operator: TermOperator::Delay,
                planned: [PlanTerm::DelayOutput(k), PlanTerm::DelayHistory(k)],
            };
            Self::history_terms(s, pins, terms, pair, |term| term.maximum_delay(maximum).interpolation(interpolation));
        }
    }

    /// The two terms of a site that has a history: the output `u` (`<name>.value`) and the history `-x`
    /// (`<name>.history`), which `carried` completes with what its operator takes. A site only the host reads has the history alone, of
    /// value `x`, which names no pin.
    fn history_terms(s: &mut PlanShape, pins: &PlanPins, terms: &mut Vec<PlanTerm>, site: HistorySite, carried: impl for<'a> FnOnce(TermSpecification<'a>) -> TermSpecification<'a>) {
        let (value, history) = (format!("{}.value", site.name), format!("{}.history", site.name));
        let [output_term, history_term] = site.planned;
        if !pins.is_output(history_term) {
            s.term(TermSpecification::new(&value, TermOperator::Direct, site.output, TermEnd::Ground).origin(&site.origin));
            terms.push(output_term);
        }
        s.term(carried(TermSpecification::new(&history, site.operator, site.output, TermEnd::Ground).origin(&site.origin)));
        terms.push(history_term);
    }

    /// The ABI's `delay_interpolation` of the order a delay site was folded to (§14.6, ABI §6.1).
    fn delay_interpolation(order: piperine_ir::HistoryInterpolation) -> DelayInterpolation {
        match order {
            piperine_ir::HistoryInterpolation::Linear => DelayInterpolation::Linear,
            piperine_ir::HistoryInterpolation::Quadratic => DelayInterpolation::Quadratic,
            piperine_ir::HistoryInterpolation::Mixed => DelayInterpolation::Mixed,
        }
    }

    /// One `NOISE` input per noise source, named by its group.
    fn noise_inputs(s: &mut PlanShape, body: Body<'_>) {
        for source in body.noise_sources() {
            let at = Self::origin_text(&source.origin);
            // the input is named by the source's group, so the host reports the sources that share
            // a name as one group; an unnamed source has no name (the host groups it by instance)
            let name = source.group.as_deref().unwrap_or("");
            s.small_signal_source(SmallSignalSourceSpecification::new(name, SmallSignalSourceKind::Noise).origin(&at));
        }
    }

    /// The one function that writes the density of every noise source, when the body has any.
    fn noise_functions(s: &mut PlanShape, pins: &PlanPins, terms: &[PlanTerm], body: Body<'_>, prepared: &PreparedValues, functions: &mut Vec<FunctionPlan>) {
        let Some(first) = body.noise_sources().first() else { return };
        // a density is read at a frequency of the sweep: the function always reads `FREQ`, so a fault names it
        let mut set = ReadSet(BTreeSet::from([PlanSource::Frequency]));
        let sources = 0..body.noise_sources().len() as u32;
        for source in sources.clone() {
            set.union(&ReadSet::target(body, Query::NoiseDensity(source)));
        }
        let writes = sources.map(|source| (PlanTarget::NoiseDensity(source), None)).collect();
        let plan = Self::function(PlanMode::Noise, &prepared.read_by(PlanMode::Noise, set), writes);
        Self::declare(s, pins, terms, body, "noise", &Self::origin_text(&first.origin), &plan);
        functions.push(plan);
    }

    /// One bound function per delay site, for the history the solver keeps.
    fn delay_functions(s: &mut PlanShape, pins: &PlanPins, terms: &[PlanTerm], body: Body<'_>, functions: &mut Vec<FunctionPlan>) {
        for (k, site) in body.delays().iter().enumerate() {
            let k = k as u32;
            // without a `max` the bound is `td` itself (D4)
            let set = ReadSet::target(body, if site.maximum.is_some() { Query::DelayMaximum(k) } else { Query::DelayTime(k) });
            let plan = Self::function(PlanMode::DelayMaximum(k), &set, vec![(PlanTarget::DelayMaximum(k), None)]);
            Self::declare(s, pins, terms, body, &format!("delay{k}.max"), &Self::origin_text(&site.origin), &plan);
            functions.push(plan);
        }
    }

    /// The one function that writes every term, the delay times and the trace records, when the body has any, and that
    /// runs the statements that can fault.
    fn terms_function(s: &mut PlanShape, pins: &PlanPins, terms: &[PlanTerm], body: Body<'_>, prepared: &PreparedValues, gradient: &GradientPartials<'_>, functions: &mut Vec<FunctionPlan>) {
        // the readouts of the explicit nodes the host reads are the business of `signals`, and the sites it reads that of their own
        // functions
        let solved: Vec<PlanTerm> = terms.iter().copied().filter(|term| !matches!(term, PlanTerm::Signal(_)) && !pins.is_output(*term)).collect();
        if solved.is_empty() && body.traces().is_empty() && !body.can_fault() {
            return;
        }
        // a term takes partials against what flows into it, and the function reads all it runs (`ReadSet::partials`)
        let sets: Vec<ReadSet> = solved.iter().map(|t| Self::term_set(body, *t, ReadSet::partials)).collect();
        let mut all = ReadSet::default();
        for term in &solved {
            all.union(&Self::term_set(body, *term, ReadSet::target));
        }
        // `terms` also writes the `TIME` of each delay, `min(td, max)`: it reads what `td` and
        // `max` read, like any other input
        let times: Vec<u32> = (0..body.delays().len() as u32).filter(|k| !pins.is_output(PlanTerm::DelayHistory(*k))).collect();
        for k in &times {
            all.union(&Self::delay_time_set(body, *k));
        }
        // and the record of each trace site, which reads what its fields and the conditions it stands under read
        let traced: Vec<ReadSet> = (0..body.traces().len() as u32).map(|k| ReadSet::target(body, Query::Trace(k))).collect();
        for set in &traced {
            all.union(set);
        }
        // and the statements that can fault, which run whatever reads them
        let faults = ReadSet::target(body, Query::Fault);
        all.union(&faults);
        // a term affine in the pins is computed with every pin read as 0, where a statement that faults by what a pin holds would
        // answer for a point the circuit is not at: such a body is evaluated at the iterate alone
        let faults_by_pins = faults.0.iter().any(|source| source.is_pin());
        let mut writes: Vec<(PlanTarget, Option<&ReadSet>)> = solved.iter().zip(&sets).map(|(t, set)| (PlanTarget::Term(*t), Some(set))).collect();
        writes.extend(times.iter().map(|k| (PlanTarget::DelayTime(*k), None)));
        writes.extend((0..pins.traces.len() as u32).map(|k| (PlanTarget::Trace(k), None)));
        let mut plan = Self::function(PlanMode::Terms, &prepared.read_by(PlanMode::Terms, all), writes);
        plan.affine = solved
            .iter()
            .map(|t| match t {
                _ if faults_by_pins => false,
                PlanTerm::Flow(b) => body.is_affine(*b),
                // which kind a switch branch's equation takes is decided per solve (§11 rule 2)
                PlanTerm::Eq(b) => body.branches()[*b as usize].kind != BranchKind::Switch && body.is_affine(*b),
                PlanTerm::Current(_) | PlanTerm::DerivativeRate(_) | PlanTerm::DelayOutput(_) | PlanTerm::ConvolutionOutput(_) | PlanTerm::LastAcceptedOutput(_) => true,
                PlanTerm::Charge(_) | PlanTerm::DerivativeState(_) | PlanTerm::DelayHistory(_) | PlanTerm::ConvolutionHistory(_) | PlanTerm::LastAcceptedHistory(_) | PlanTerm::Signal(_) => false,
            })
            .chain(std::iter::repeat_n(false, times.len() + pins.traces.len()))
            .collect();
        gradient.declare(&mut plan);
        Self::declare(s, pins, terms, body, "terms", &Self::origin_text(body.origin()), &plan);
        functions.push(plan);
    }

    /// Adds one `GLOBAL NAMED` pin per session parameter of the body, named the parameter, holding
    /// the layout [`SESSION_PARAMETER`] (the value, then a `known` byte the solver sets when the host
    /// gave the parameter): always `OPTIONAL`: a host that gives none leaves the pin unknown, and the
    /// read is `None` (user decision 2026-11-23: `simparam(name)` is an `Option<f64>`).
    fn session_parameter_pins(s: &mut PlanShape, body: Body<'_>) -> Vec<u32> {
        body.session_parameters()
            .iter()
            .map(|parameter| {
                let at = format!("{}:{}:{}", parameter.origin.file, parameter.origin.line, parameter.origin.column);
                let linkage = Linkage::session_parameter().optional();
                s.discrete_pin(DiscretePinSpecification::new(&parameter.name, &SESSION_PARAMETER, linkage).origin(&at))
            })
            .collect()
    }

    /// What the delay of site `k`, `min(td, max)`, reads.
    fn delay_time_set(body: Body<'_>, k: u32) -> ReadSet {
        let mut set = ReadSet::target(body, Query::DelayTime(k));
        set.union(&ReadSet::target(body, Query::DelayMaximum(k)));
        set
    }

    /// What term `t` reads, each target's reads given by `reads` (`ReadSet::target`, or `ReadSet::partials` for what flows into it).
    fn term_set(body: Body<'_>, t: PlanTerm, reads: fn(Body<'_>, Query) -> ReadSet) -> ReadSet {
        match t {
            PlanTerm::Flow(b) => reads(body, Query::Flow(b)),
            PlanTerm::Charge(b) => reads(body, Query::Charge(b)),
            PlanTerm::Current(b) => ReadSet([PlanSource::BranchFlow(b)].into_iter().collect()),
            PlanTerm::DerivativeRate(k) => ReadSet([PlanSource::Derivative(k)].into_iter().collect()),
            PlanTerm::DerivativeState(k) => reads(body, Query::Derivative(k)),
            PlanTerm::DelayOutput(k) => ReadSet([PlanSource::Delay(k)].into_iter().collect()),
            PlanTerm::DelayHistory(k) => reads(body, Query::DelayInput(k)),
            PlanTerm::ConvolutionOutput(k) => ReadSet([PlanSource::Convolution(k)].into_iter().collect()),
            PlanTerm::ConvolutionHistory(k) => reads(body, Query::ConvolutionInput(k)),
            PlanTerm::LastAcceptedOutput(k) => ReadSet([PlanSource::LastAccepted(k)].into_iter().collect()),
            PlanTerm::LastAcceptedHistory(k) => reads(body, Query::LastAcceptedInput(k)),
            PlanTerm::Signal(k) => reads(body, Query::Observable(k)),
            PlanTerm::Eq(b) => {
                let mut set = reads(body, Query::Flow(b));
                let branch = &body.branches()[b as usize];
                // a switch branch's equation is `f - Σ flow` or `f` when no potential is enabled
                if branch.kind == BranchKind::Switch {
                    set.0.insert(PlanSource::BranchFlow(b));
                }
                for end in [branch.plus, branch.minus] {
                    if let Terminal::Node(i) = end {
                        set.0.insert(PlanSource::Node(i));
                    }
                }
                set
            }
        }
    }

    /// A function reading `all`, writing `writes`; a write with a set gets one partial per
    /// differentiable read of that set.
    pub(crate) fn function(mode: PlanMode, all: &ReadSet, writes: Vec<(PlanTarget, Option<&ReadSet>)>) -> FunctionPlan {
        let reads: Vec<PlanSource> = all.0.iter().copied().collect();
        let slots = reads.iter().take_while(|s| s.is_differentiable()).count();
        let mut partials = Vec::new();
        for (w, (_, set)) in writes.iter().enumerate() {
            let Some(set) = set else { continue };
            for (slot, source) in reads[..slots].iter().enumerate() {
                if set.0.contains(source) {
                    partials.push((w, slot));
                }
            }
        }
        let affine = vec![false; writes.len()];
        FunctionPlan { mode, reads, slots, writes: writes.into_iter().map(|(t, _)| t).collect(), partials, affine, read_partials: Vec::new() }
    }

    /// Adds `plan` to the shape as function `name`: each read and write names the cell the plan computes for it,
    /// in the authoring surface's terms; the two halves of a stimulus strength are one write.
    pub(crate) fn declare(s: &mut PlanShape, pins: &PlanPins, terms: &[PlanTerm], body: Body<'_>, name: &str, origin: &str, plan: &FunctionPlan) {
        let limits = body.limits().len() as u32;
        let stims = body.stimuli().len() as u32;
        let mut function = FunctionSpecification::new(name).origin(origin);
        let reads: Vec<_> = plan
            .reads
            .iter()
            .map(|r| {
                let read = Self::read(s, pins, limits, stims, *r).element(r.element());
                function.read_bytes(read, s.read_length(read))
            })
            .collect();
        let mut writes: Vec<WritePosition> = Vec::with_capacity(plan.writes.len());
        for target in &plan.writes {
            match *target {
                // the imaginary half is the second eight bytes of the real half's write
                PlanTarget::StimulusImaginary(_) if !writes.is_empty() => writes.push(writes[writes.len() - 1]),
                _ => {
                    let write = Self::write(s, pins, terms, limits, stims, *target);
                    writes.push(function.write_bytes(write, s.write_length(write)));
                }
            }
        }
        for (w, slot) in &plan.partials {
            function.partial(writes[*w], reads[*slot]);
        }
        for partial in &plan.read_partials {
            function.partial_at(writes[partial.write], 0, reads[partial.read], partial.byte);
        }
        s.function(function);
    }

    /// The write a target names, in the authoring surface's terms.
    fn write(s: &PlanShape, pins: &PlanPins, terms: &[PlanTerm], limits: u32, stims: u32, w: PlanTarget) -> Write {
        match w {
            PlanTarget::Term(t) => s.term_write(terms.iter().position(|x| *x == t).unwrap_or(usize::MAX) as u32, aspect::TERM_VALUE),
            PlanTarget::Proposed(k) => s.input_write(k, aspect::LIMIT_PROPOSED),
            PlanTarget::Limited(k) => s.input_write(k, aspect::LIMIT_VALUE),
            PlanTarget::StimulusReal(k) => s.input_write(limits + k, aspect::SMALL_SIGNAL_SOURCE_STRENGTH),
            PlanTarget::StimulusImaginary(k) => s.input_write(limits + k, aspect::SMALL_SIGNAL_SOURCE_STRENGTH),
            PlanTarget::Check(p) => s.pin_write(pins.checks.get(p as usize).copied().flatten().unwrap_or(GROUND), aspect::DISCRETE_PIN_VALUE),
            PlanTarget::Carrier(c) => s.pin_write(pins.carrier(c), aspect::DISCRETE_PIN_VALUE),
            PlanTarget::ResolvedDrive(c) => s.pin_write(pins.resolved_drive(c), aspect::DISCRETE_PIN_VALUE),
            // ABI §7.1: an event pin is written through its `CHANGED` byte (nonzero fires it).
            PlanTarget::EventPin(k) => s.pin_write(pins.events.get(k as usize).copied().unwrap_or(GROUND), aspect::EVENT_PIN_FIRED),
            PlanTarget::Delayed(k) => s.pin_write(pins.delayed(k).map_or(GROUND, |d| d.value), aspect::DISCRETE_PIN_VALUE),
            PlanTarget::ElementDrive(k) => s.pin_write(pins.element_drive(k), aspect::DISCRETE_PIN_VALUE),
            PlanTarget::DelayedEventPin(k) => s.pin_write(pins.delayed(k).map_or(GROUND, |d| d.event), aspect::EVENT_PIN_FIRED),
            PlanTarget::Watch(k) => s.watch_write(pins.watches.get(k as usize).copied().flatten().unwrap_or(GROUND)),
            PlanTarget::Timer(k) => s.pin_write(pins.timer(k), aspect::EVENT_PIN_FIRED),
            PlanTarget::Reached(k) => s.pin_write(pins.reached(k), aspect::DISCRETE_PIN_VALUE),
            PlanTarget::Rearm { event, cause } => s.pin_write(pins.rearm(event, cause), aspect::EVENT_PIN_FIRED),
            PlanTarget::Record(stream) => s.pin_write(pins.record(stream), aspect::DISCRETE_PIN_VALUE),
            PlanTarget::Cap(site) => s.watch_write(pins.cap(site)),
            PlanTarget::Ttol(k) => s.pin_write(pins.ttol(k), aspect::DISCRETE_PIN_VALUE),
            PlanTarget::Etol(k) => s.pin_write(pins.etol(k), aspect::DISCRETE_PIN_VALUE),
            PlanTarget::DerivativeAbstol(k) => s.pin_write(pins.derivative_abstol(k), aspect::DISCRETE_PIN_VALUE),
            PlanTarget::Trace(k) => s.watch_write(pins.trace(k)),
            PlanTarget::OperatingPointVariable(k) => s.variable_write(k),
            PlanTarget::Prepared => s.pin_write(pins.prepared.unwrap_or(GROUND), aspect::DISCRETE_PIN_VALUE),
            PlanTarget::NoiseDensity(k) => s.input_write(limits + stims + k, aspect::SMALL_SIGNAL_SOURCE_STRENGTH),
            PlanTarget::DelayTime(k) => s.term_write(terms.iter().position(|x| *x == PlanTerm::DelayHistory(k)).unwrap_or(usize::MAX) as u32, aspect::TERM_DELAY),
            PlanTarget::DelayMaximum(k) => s.pin_write(pins.delay_maximum(k), aspect::DISCRETE_PIN_VALUE),
            PlanTarget::KernelValue(k) => s.term_write(Self::convolution_term(terms, k), aspect::TERM_KERNEL_VALUE),
            PlanTarget::SteadyGain(k) => s.term_write(Self::convolution_term(terms, k), aspect::TERM_STEADY_GAIN),
            PlanTarget::Response(k) => s.term_write(Self::convolution_term(terms, k), aspect::TERM_RESPONSE),
            PlanTarget::ConvolutionRelativeTolerance(k) => s.pin_write(pins.convolution_relative_tolerance(k), aspect::DISCRETE_PIN_VALUE),
            PlanTarget::ConvolutionAbsoluteTolerance(k) => s.pin_write(pins.convolution_absolute_tolerance(k), aspect::DISCRETE_PIN_VALUE),
        }
    }

    /// The index in the shape of the `CONVOLUTION` term of convolution site `k`; out of range when the body has none.
    pub(crate) fn convolution_term(terms: &[PlanTerm], k: u32) -> u32 {
        terms.iter().position(|x| *x == PlanTerm::ConvolutionHistory(k)).unwrap_or(usize::MAX) as u32
    }

    /// The read a source names, in the authoring surface's terms; `limits` is the body's count of `limit` sites (the
    /// `STIM` inputs follow them) and `stims` its count of `ac_stim` sites (the `NOISE` inputs follow those).
    pub(crate) fn read(s: &PlanShape, pins: &PlanPins, limits: u32, stims: u32, r: PlanSource) -> Read {
        if let Some(term) = pins.output_term(r) {
            return Read::term_output(TermIndex::at(term));
        }
        match r {
            PlanSource::Node(i) => s.pin_read(pins.node(i), aspect::DISCRETE_PIN_VALUE),
            PlanSource::BranchFlow(b) => s.pin_read(pins.branches[b as usize].unwrap_or(GROUND), aspect::DISCRETE_PIN_VALUE),
            PlanSource::Derivative(k) => s.pin_read(pins.derivative(k), aspect::DISCRETE_PIN_VALUE),
            PlanSource::Delay(k) => s.pin_read(pins.delay(k), aspect::DISCRETE_PIN_VALUE),
            PlanSource::Convolution(k) => s.pin_read(pins.convolution(k), aspect::DISCRETE_PIN_VALUE),
            PlanSource::LastAccepted(k) => s.pin_read(pins.last_accepted(k), aspect::DISCRETE_PIN_VALUE),
            PlanSource::KernelLag(term) => Read::term_kernel_lag(TermIndex::at(term)),
            PlanSource::LimitValue(k) => s.input_read(k, aspect::LIMIT_VALUE),
            PlanSource::StimulusValue(k) => s.input_read(limits + k, aspect::LIMIT_VALUE),
            PlanSource::NoiseValue(k) => s.input_read(limits + stims + k, aspect::LIMIT_VALUE),
            PlanSource::Param(i) => s.pin_read(i, aspect::DISCRETE_PIN_VALUE),
            PlanSource::ParamPrevious(i) => s.pin_read(i, aspect::DISCRETE_PIN_PREVIOUS),
            PlanSource::ParamChanged(i) => s.pin_read(i, aspect::DISCRETE_PIN_CHANGED),
            PlanSource::Carrier(c) => s.pin_read(pins.carrier(c), aspect::DISCRETE_PIN_VALUE),
            PlanSource::Others(c) => s.pin_read(pins.others(c), aspect::DISCRETE_PIN_VALUE),
            PlanSource::CarrierPrevious(c) => s.pin_read(pins.carrier(c), aspect::DISCRETE_PIN_PREVIOUS),
            PlanSource::CarrierChanged(c) => s.pin_read(pins.carrier(c), aspect::DISCRETE_PIN_CHANGED),
            PlanSource::Delayed(k) => s.pin_read(pins.delayed(k).map_or(GROUND, |d| d.value), aspect::DISCRETE_PIN_VALUE),
            PlanSource::DelayedChanged(k) => s.pin_read(pins.delayed(k).map_or(GROUND, |d| d.value), aspect::DISCRETE_PIN_CHANGED),
            PlanSource::Crossed(k) => s.pin_read(pins.crossed.get(k as usize).copied().flatten().unwrap_or(GROUND), aspect::DISCRETE_PIN_CHANGED),
            PlanSource::Timer(k) => s.pin_read(pins.timer(k), aspect::DISCRETE_PIN_CHANGED),
            PlanSource::Reached(k) => s.pin_read(pins.reached(k), aspect::DISCRETE_PIN_VALUE),
            PlanSource::Temperature => s.pin_read(pins.temperature.unwrap_or(GROUND), aspect::DISCRETE_PIN_VALUE),
            PlanSource::TemperatureGiven => s.pin_read(pins.temperature_given.unwrap_or(GROUND), aspect::DISCRETE_PIN_VALUE),
            PlanSource::Gmin => Read::minimum_conductance(),
            PlanSource::SourceScale => Read::source_scale(),
            PlanSource::LimitLast(k) => s.input_read(k, aspect::LIMIT_PREVIOUS),
            PlanSource::LimitAge(k) => s.input_read(k, aspect::LIMIT_AGE),
            PlanSource::Static => Read::equilibrium(),
            PlanSource::Time => Read::time(),
            PlanSource::Resolution => s.pin_read(pins.resolution.unwrap_or(GROUND), aspect::DISCRETE_PIN_VALUE),
            PlanSource::Frequency => Read::frequency(),
            PlanSource::Analysis(kind) => s.pin_read(pins.analysis.iter().find(|(k, _)| *k == kind).map_or(GROUND, |(_, pin)| *pin), aspect::DISCRETE_PIN_VALUE),
            PlanSource::Fired(k) => s.pin_read(pins.events.get(k as usize).copied().unwrap_or(GROUND), aspect::DISCRETE_PIN_CHANGED),
            PlanSource::Settle => s.pin_read(pins.settle.unwrap_or(GROUND), aspect::DISCRETE_PIN_CHANGED),
            PlanSource::SessionParameter(k) => s.pin_read(pins.session_parameter(k), aspect::DISCRETE_PIN_VALUE),
            PlanSource::Whole(c) => s.pin_read(pins.carrier(c), aspect::DISCRETE_PIN_VALUE),
            PlanSource::Element(c, _, part) => s.pin_read(pins.carrier(c), part),
            PlanSource::Prepared => s.pin_read(pins.prepared.unwrap_or(GROUND), aspect::DISCRETE_PIN_VALUE),
        }
    }

    /// What each branch receives from the `analog` block, nested contributions included. A `ddt`
    /// addend under a condition is a `Charge` term of a flow or potential branch, but not of a
    /// switch branch: there only an unconditional whole `ddt` addend is (a conditional one is a
    /// derivative site, design mechanism 2).
    fn received(body: Body<'_>) -> Vec<PlanReceived> {
        let ir = body.ir();
        let mut received = vec![PlanReceived::default(); body.branches().len()];
        for contribution in body.contributions() {
            let Some(r) = received.get_mut(contribution.branch as usize) else { continue };
            let switch = body.branches()[contribution.branch as usize].kind == BranchKind::Switch;
            for a in contribution.addends {
                match a.operator {
                    Operator::Direct => r.direct = true,
                    Operator::Ddt => {
                        if !switch || contribution.conditions.is_empty() {
                            let whole = body.whole_derivatives().iter().find(|w| w.value == a.value).and_then(|w| w.abstol);
                            r.ddt_abstol = match (r.ddt, r.ddt_abstol, whole) {
                                (false, _, whole) => whole,
                                (true, Some(held), Some(whole)) => Some(if whole.get() < held.get() { whole } else { held }),
                                (true, ..) => None,
                            };
                            r.ddt = true;
                        }
                        if r.ddt && r.ddt_origin.is_none() {
                            r.ddt_origin = body.whole_derivatives().iter().find(|w| w.value == a.value).map(|w| w.origin.clone());
                        }
                    }
                }
                if r.origin.is_none() {
                    r.origin = Some(ir.expression_origin(a.value).clone());
                }
            }
        }
        received
    }

    /// The `bound_step` sites of the body's `analog` block, in order.
    pub(crate) fn bound_steps(body: Body<'_>) -> Vec<u32> {
        let ir = body.ir();
        body.analog()
            .unwrap_or(&[])
            .iter()
            .filter_map(|id| match ir.statement(*id) {
                Statement::BoundStep { site, .. } => Some(*site),
                _ => None,
            })
            .collect()
    }

    /// The tolerances of a branch's private flow unknown, `[potential, flow]` as a node pin's are:
    /// the smaller of the two ends' natures' `abstol` (§17.1 rules 1 and 2 give a branch unknown
    /// and its row the nature's flow `abstol`). An end that is ground contributes none; a branch
    /// between two grounds, or of a nature without `flow`, leaves the slot zero (the session's).
    fn branch_abstol(body: Body<'_>, branch: &Branch) -> [f64; 2] {
        let ir = body.ir();
        let mut abstol = [0.0_f64; 2];
        for end in [branch.plus, branch.minus] {
            let Terminal::Node(i) = end else { continue };
            let nature = ir.nature(body.nodes()[i as usize].nature);
            let ends = [nature.potential().abstol.get(), nature.flow().map_or(0.0, |q| q.abstol.get())];
            for (slot, tolerance) in abstol.iter_mut().zip(ends) {
                if tolerance > 0.0 && (*slot == 0.0 || tolerance < *slot) {
                    *slot = tolerance;
                }
            }
        }
        abstol
    }

    /// Whether any target of the body reads `temperature()`.
    fn reads_temperature(body: Body<'_>) -> bool {
        Self::queries(body).iter().any(|q| body.dependencies(*q).environment.contains(&ValueEnvironment::Temperature))
    }

    /// Whether any target of the body reads whether the run set its temperature.
    fn reads_temperature_given(body: Body<'_>) -> bool {
        Self::queries(body).iter().any(|q| body.dependencies(*q).environment.contains(&ValueEnvironment::TemperatureGiven))
    }

    /// The analysis kinds some target of the body reads, and `Transient` for a body with an `at`, in `ValueAnalysisKind`
    /// order.
    fn reads_analysis(body: Body<'_>) -> Vec<ValueAnalysisKind> {
        let mut kinds: BTreeSet<ValueAnalysisKind> = Self::queries(body)
            .iter()
            .flat_map(|q| body.dependencies(*q).environment)
            .filter_map(|e| match e {
                ValueEnvironment::Analysis(kind) => Some(kind),
                _ => None,
            })
            .collect();
        // an `at` is armed in a transient alone (§16.1 rule 3), so its arming reaction reads whether one is running
        if body.events().iter().any(|e| matches!(e.source, EventSource::At(_))) {
            kinds.insert(ValueAnalysisKind::Transient);
        }
        kinds.into_iter().collect()
    }

    /// The `GLOBAL` and the name of the pin of analysis kind `kind`.
    pub(crate) fn analysis_pin(kind: ValueAnalysisKind) -> (Linkage, &'static str) {
        match kind {
            ValueAnalysisKind::Dc => (Linkage::analysis_dc(), "analysis:dc"),
            ValueAnalysisKind::Transient => (Linkage::analysis_transient(), "analysis:tran"),
            ValueAnalysisKind::Ac => (Linkage::analysis_ac(), "analysis:ac"),
            ValueAnalysisKind::Noise => (Linkage::analysis_noise(), "analysis:noise"),
            ValueAnalysisKind::DcSweep => (Linkage::analysis_dc_sweep(), "analysis:dc_sweep"),
        }
    }

    /// Every dependency query of a body the shape computes: all it has (`Body::targets`) but the observables the shape does not carry.
    fn queries(body: Body<'_>) -> Vec<Query> {
        let carried = Self::carried_observables(body);
        body.targets().into_iter().filter(|query| !matches!(query, Query::Observable(k) if !carried.contains(k))).collect()
    }

    /// Whether the shape of `body` computes something that reads `others()` of resolved carrier `carrier`, and so has its others pin.
    pub(crate) fn reads_others(body: Body<'_>, carrier: u32) -> bool {
        Self::queries(body).into_iter().any(|query| body.others_reads(query).contains(&carrier))
    }

    /// Whether carrier `c` of `body` is a `PORT` pin of its shape, bound by the netlist to the
    /// instance's net: an `in` or `out` port, or a `signal` a child's carrier port is bound to.
    pub fn carrier_is_port(body: Body<'_>, c: u32) -> bool {
        PlanDigital::is_port(body, c)
    }

    /// The shape every instance of this body gets.
    pub fn shape(&self) -> &RawShape<'_> {
        self.shape.raw()
    }

    /// The frozen shape every instance of this body gets, as a device of the authoring surface returns it.
    pub fn shared_shape(&self) -> &SharedShape {
        &self.shape
    }

    /// The builder calls the shape was made of, in the order they were made.
    pub fn builder(&self) -> &ShapeBuilder {
        &self.builder
    }

    /// What each function of the shape computes, in the shape's order.
    pub fn functions(&self) -> &[FunctionPlan] {
        &self.functions
    }

    /// The carriers some function has a partial against, by index in the body: those whose value is one of the reals of generic
    /// code. None in a build with no gradient request.
    pub fn differentiated_carriers(&self) -> BTreeSet<u32> {
        let carrier = |function: &FunctionPlan, partial: &ReadPartial| match function.reads.get(partial.read) {
            Some(PlanSource::Carrier(carrier)) => Some(*carrier),
            _ => None,
        };
        self.functions.iter().flat_map(|function| function.read_partials.iter().filter_map(move |partial| carrier(function, partial))).collect()
    }

    /// What each reaction of the shape does, in the shape's order.
    pub fn reactions(&self) -> &[ReactionPlan] {
        &self.reactions
    }

    /// The values params alone give, computed once per change of them.
    pub fn prepared(&self) -> &PreparedValues {
        &self.prepared
    }

    /// Every read of a function of the digital half, in function order.
    pub fn digital_reads(&self) -> impl Iterator<Item = &PlanSource> {
        self.functions.iter().filter(|function| function.mode.is_digital()).flat_map(|function| function.reads.iter())
    }
}
