//! The analog half of bind (ABI §8.2, §8.3, design `device::plan`): each
//! instance's shape is validated, its analog functions are taken (F2: a
//! function that writes no pin), every term target is resolved to a row, and
//! the matrix pattern is built from the declarations alone: each term row
//! against each continuous pin a partial of that term names, directly or
//! through a `LIMIT` input's `PROPOSED` partials (`g·p`, ABI §6.2). The
//! pattern depends on no value, so it is the same in every solve (C13).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::raw::RawShape;
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, EventPinIndex, FunctionIndex, WritePosition};
use piperine_abi::function_kind::FunctionKind;
use piperine_abi::shape::specification::{
    Aspect, DelayInterpolation, FunctionSpecification, LimitSpecification, Read, SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator, ToleranceSource, TypedRead, TypedWrite,
};
use piperine_abi::shape::view::ShapeView;

use crate::error::AnalogError;
use crate::netlist::{AnalogReference, AnalogNetlist, BranchIdentifier};

use super::differentiation::DerivativeClassification;
use super::force::ForceRow;

/// What the owner bound one pin of an instance to.
#[derive(Clone, Debug, PartialEq)]
pub enum AnalogBinding {
    /// A continuous pin's unknown (a ground reference counts as `Ground`).
    Unknown(AnalogReference),
    /// The reference node.
    Ground,
    /// A slot of the assembly's own copy of the discrete pins its functions
    /// read (ABI §10: "its own copy, updated only by boundary events").
    Discrete(u32),
    /// A param that lies in a slot with the other params of its instance (their param net): the bytes of the pin's size
    /// from `offset`, of a slot of `size` bytes.
    Field {
        /// The slot.
        slot: u32,
        /// The first byte of the param in it.
        offset: u32,
        /// The bytes of the whole slot.
        size: u32,
    },
    /// Nothing: an unbound optional pin, or a pin the analog side never reads.
    Absent,
}

/// One instance handed to bind: its path, its handle and one binding per pin, one vector per pin table.
#[derive(Debug)]
pub struct AnalogInstance {
    /// Instance path used to identify the device and report errors.
    pub path: String,
    /// Device handle supplying the shape and analog functions.
    pub handle: DeviceHandle,
    /// The binding of each continuous pin, by `ContinuousPinIndex`.
    pub continuous_pins: Vec<AnalogBinding>,
    /// The binding of each discrete pin, by `DiscretePinIndex`.
    pub discrete_pins: Vec<AnalogBinding>,
    /// The binding of each event pin, by `EventPinIndex`.
    pub event_pins: Vec<AnalogBinding>,
}

/// Where the bytes of one read come from in a solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DevicePlanSource {
    /// The unknown at this index of the iterate.
    Unknown(usize),
    /// Ground, an unbound discrete pin or a small-signal source's value: all zero (P3).
    Zero,
    /// A discrete slot's bytes.
    Slot(usize),
    /// The bytes of a discrete slot from `offset`, as many as the read takes: one param of a param net.
    Field {
        /// The slot.
        slot: u32,
        /// The first byte of the param in it.
        offset: u32,
    },
    /// A discrete slot's bytes before its most recent change.
    Previous(usize),
    /// The value a limit holds for the present iteration, by the limit's index.
    LimitValue(usize),
    /// The value a limit held before this iteration, by the limit's index.
    LimitPrevious(usize),
    /// How old the value a limit holds is, by the limit's index.
    LimitAge(usize),
    /// A coordinate of the solve.
    Ambient(AmbientRead),
    /// The lag at which the solver asks a `CONVOLUTION` term's kernel (ABI §6.1.1).
    KernelLag,
    /// The output of a term that names no pin, by the term's index.
    TermOutput(usize),
}

/// When the bytes of a read can differ from those of its function's last call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadChange {
    /// Never: they are zero.
    Never,
    /// Only after a discrete slot changes (`Assembly::set_discrete`): a param, which a host's `set` changes between the
    /// analyses of a session, or a value the discrete side commits.
    Discrete,
    /// At any call: the iterate, the values the limits and the terms hold, the coordinates of the solve.
    Solve,
}

impl DevicePlanSource {
    /// When the bytes read from this source can change.
    pub(crate) fn change(self) -> ReadChange {
        match self {
            DevicePlanSource::Zero => ReadChange::Never,
            DevicePlanSource::Slot(_) | DevicePlanSource::Previous(_) | DevicePlanSource::Field { .. } => ReadChange::Discrete,
            DevicePlanSource::Unknown(_)
            | DevicePlanSource::LimitValue(_)
            | DevicePlanSource::LimitPrevious(_)
            | DevicePlanSource::LimitAge(_)
            | DevicePlanSource::Ambient(_)
            | DevicePlanSource::KernelLag
            | DevicePlanSource::TermOutput(_) => ReadChange::Solve,
        }
    }
}

/// One read placed in the packed bytes of its function.
#[derive(Debug)]
pub(crate) struct PackedRead {
    /// Where its bytes come from.
    pub source: DevicePlanSource,
    /// Which of the packed bytes are its own.
    pub cell: std::ops::Range<usize>,
}

/// The packed bytes of a function's reads, one after the other, split once, at bind, by when each read can change
/// ([`DevicePlanSource::change`]): a read that never does is in neither list and stays zero.
#[derive(Debug)]
pub(crate) struct ReadLayout {
    /// The length of the packed bytes.
    pub length: usize,
    /// The reads that change only with the discrete slots.
    pub discrete: Vec<PackedRead>,
    /// The reads packed again at every call.
    pub solve: Vec<PackedRead>,
}

impl ReadLayout {
    /// The layout of `reads`, each the source and byte length of one, by read position.
    fn of(reads: &[(DevicePlanSource, usize)]) -> ReadLayout {
        let mut layout = ReadLayout { length: 0, discrete: Vec::new(), solve: Vec::new() };
        for &(source, length) in reads {
            let read = PackedRead { source, cell: layout.length..layout.length + length };
            layout.length += length;
            match source.change() {
                ReadChange::Never => {}
                ReadChange::Discrete => layout.discrete.push(read),
                ReadChange::Solve => layout.solve.push(read),
            }
        }
        layout
    }

    /// Every read whose bytes are not always zero.
    pub(crate) fn changing(&self) -> impl Iterator<Item = &PackedRead> {
        self.discrete.iter().chain(&self.solve)
    }
}

/// A coordinate of the solve a function reads (ABI §7.1, the call's own aspects).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AmbientRead {
    /// The time of the solve.
    Time,
    /// The frequency of the sweep point.
    Frequency,
    /// Whether the solve is an equilibrium solve: one byte.
    Equilibrium,
    /// The continuation conductance.
    MinimumConductance,
    /// The continuation scale of the independent sources.
    SourceScale,
}

impl AmbientRead {
    /// The coordinate an aspect reads; `None` for an aspect that is no coordinate a solve supplies.
    fn of(aspect: Aspect) -> Option<AmbientRead> {
        match aspect {
            Aspect::Time => Some(AmbientRead::Time),
            Aspect::Frequency => Some(AmbientRead::Frequency),
            Aspect::Equilibrium => Some(AmbientRead::Equilibrium),
            Aspect::MinimumConductance => Some(AmbientRead::MinimumConductance),
            Aspect::SourceScale => Some(AmbientRead::SourceScale),
            _ => None,
        }
    }
}

/// The held value a partial of a term differentiates against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeldRead {
    /// The value of the limit at this index.
    Limit(usize),
    /// The value of the small-signal source at this index.
    Source(usize),
    /// The output of the term at this index, which names no pin.
    Output(usize),
}

/// One analog function taken from a shape.
#[derive(Debug)]
pub(crate) struct FnPlan {
    /// Its index in the shape's `functions`.
    pub function_index: u32,
    /// The function's name.
    pub name: String,
    /// The function's origin.
    pub origin: String,
    /// The source and byte length of each read, by read position.
    pub reads: Vec<(DevicePlanSource, usize)>,
    /// Where `reads` lie in the bytes a call takes.
    pub layout: ReadLayout,
    /// The byte length of each write, by write position.
    pub write_lengths: Vec<usize>,
    /// One byte per partial: 1 when a Newton solve seeds it (against a
    /// continuous pin or a held value; never against a param).
    pub seed: Vec<u8>,
    /// One zero byte per partial: what a call for the values alone asks.
    pub unseeded: Vec<u8>,
    /// Writes a term with an end or a limit, or is called for itself (ABI §7.2): needed by every Newton solve.
    pub rows: bool,
    /// Writes unlinked terms and no other (`TermPlan::unlinked`): needed where one of them is asked for, and in no solve.
    pub unlinked: bool,
    /// Writes the value, the delay or the kernel of a term whose output is kept beside the solve (`TermPlan::keeps_output`): called where
    /// the outputs are computed, and in no solve.
    pub output: bool,
    /// Writes a limit's proposed or held value: runs before the readers.
    pub limits: bool,
    /// Writes a stimulus strength: needed by a small-signal sweep.
    pub stimulus: bool,
    /// Writes a noise strength: needed by a noise sweep only.
    pub noise: bool,
    /// Writes a crossing, a step bound or an operating-point variable: needed at an accepted solution.
    pub watch: bool,
    /// Writes operating-point variables and nothing else: its panic leaves them without a value and fails no solve (§21 rule 6).
    pub observes: bool,
    /// Which description of a `CONVOLUTION` term's kernel it writes, if any.
    pub kernel: KernelRole,
    /// `(write position, trace index)` of each trace it writes.
    pub traces: Vec<(usize, usize)>,
    /// For each read, the discrete pin it reads, in any aspect; `None` for any other read.
    pub discrete_reads: Vec<Option<DiscretePinIndex>>,
    /// For each partial, the real written and the real read it relates.
    pub partial_places: Vec<PartialPlace>,
    /// For each write, whether it takes a partial against every read that flows into it, so that one missing against a read
    /// other writes differentiate against is a true zero: the values of terms and crossings and the proposed values of limits. The
    /// solver ignores the partials of a `LAST_ACCEPTED` term, and nothing asks for those of the other writes (ABI §7.2).
    pub differentiated_writes: Vec<bool>,
}

/// The two reals one declared partial relates (ABI §7.4), each by its position in the function and its byte there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PartialPlace {
    /// The position of the write.
    pub write: usize,
    /// The byte of the real in the write.
    pub write_byte: usize,
    /// The position of the read.
    pub read: usize,
    /// The byte of the real in the read.
    pub read_byte: usize,
}

/// One term: its rows and the columns its partials reach.
#[derive(Debug)]
pub(crate) struct TermPlan {
    /// The term's name.
    pub name: String,
    /// The term's origin.
    pub origin: String,
    /// What the term adds to its rows.
    pub operator: TermOperator,
    /// The unknown the solver gives the output of a term that names no pin and that a solve reads (ABI §6.1.3): the term stands
    /// on its row as `minus`, and the row holds 1 for it, so that it solves `output - operator(value) = 0`.
    pub defined: Option<AnalogReference>,
    /// Whether the shape gives it no end, `GROUND` on both sides: it adds to no equation, so no solve reads it, and its value and
    /// partials say what a small-signal analysis asked for it gives at a solution.
    pub unlinked: bool,
    /// The row of the positive end; `None` for ground.
    pub plus: Option<AnalogReference>,
    /// The row of the negative end; `None` for ground.
    pub minus: Option<AnalogReference>,
    /// The function (index into `DeviceInstancePlan::functions`) and write position of its value.
    pub value: Option<(usize, usize)>,
    /// The function and write position of a `DELAY` term's delay (its `td`).
    pub delay: Option<(usize, usize)>,
    /// The discrete slot of a `DELAY` term's `max`; `None`: unbounded.
    pub max: Option<usize>,
    /// How a `DELAY` term reads its history between accepted points (ABI §6.1).
    pub interpolation: DelayInterpolation,
    /// The discrete slot of a `DDT` term's own tolerance; `None`: the run's `chgtol`.
    pub abstol: Option<usize>,
    /// What a `CONVOLUTION` term reads besides its value: where its kernel's three descriptions are
    /// written and its compaction tolerances.
    pub kernel: KernelPlan,
    /// `(partial, column)`: partials of the value against a continuous pin.
    pub direct: Vec<(usize, AnalogReference)>,
    /// `(partial, held value)`: partials of the value against a limit's or a small-signal source's value.
    pub via: Vec<(usize, HeldRead)>,
}

impl TermPlan {
    /// Whether the term names no pin and keeps a history: its output is computed after a solve and read as `TERM_OUTPUT` (ABI §6.1).
    pub fn keeps_output(&self) -> bool {
        self.unlinked && self.operator != TermOperator::Direct
    }
}

/// Which description of a `CONVOLUTION` term's kernel a function writes (ABI §6.1.1, §7.3 condition 4:
/// one, and nothing else).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KernelRole {
    /// No kernel aspect.
    None,
    /// `TERM_KERNEL_VALUE`: called by a transient solve at each lag it needs.
    SecondIntegral,
    /// `TERM_STEADY_GAIN`: needed by every solve.
    SteadyGain,
    /// `TERM_RESPONSE`: needed by a small-signal sweep.
    Response,
}

impl KernelRole {
    /// The kernel aspect `specification` writes.
    fn of(specification: &FunctionSpecification<'_>) -> KernelRole {
        let written = |aspect: Aspect| specification.writes.iter().any(|typed| typed.write.aspect() == aspect);
        if written(Aspect::TermKernelValue) {
            KernelRole::SecondIntegral
        } else if written(Aspect::TermSteadyGain) {
            KernelRole::SteadyGain
        } else if written(Aspect::TermResponse) {
            KernelRole::Response
        } else {
            KernelRole::None
        }
    }
}

/// The kernel of one `CONVOLUTION` term (ABI §6.1.1): the function and write position of each of
/// its three descriptions, and the discrete slots of its compaction tolerances.
#[derive(Debug, Default)]
pub(crate) struct KernelPlan {
    /// The function and write position of `TERM_KERNEL_VALUE`, the second integral at a lag.
    pub second_integral: Option<(usize, usize)>,
    /// The function and write position of `TERM_STEADY_GAIN`.
    pub steady_gain: Option<(usize, usize)>,
    /// The function and write position of `TERM_RESPONSE`.
    pub response: Option<(usize, usize)>,
    /// The discrete slot of `compaction_relative_tolerance`; `None`: the run's.
    pub relative_tolerance: Option<usize>,
    /// The discrete slot of `compaction_absolute_tolerance`; `None`: the run's.
    pub absolute_tolerance: Option<usize>,
}

/// One limit (ABI §6.2), by its index in the limit table.
#[derive(Debug)]
pub(crate) struct LimitPlan {
    /// The limit's name.
    pub name: String,
    /// The limit's origin.
    pub origin: String,
    /// The function and write position of its proposed value.
    pub proposed: Option<(usize, usize)>,
    /// The function and write position of its held value.
    pub limited: Option<(usize, usize)>,
    /// `(partial, column)`: partials of the proposed value against a continuous pin, in the function that writes
    /// it.
    pub partial: Vec<(usize, AnalogReference)>,
    /// The partials of the proposed value against the value of another limit: a limit whose input reads a limited value.
    pub chain: Vec<LimitChain>,
    /// `(partial, source)`: partials of the proposed value against the value of a small-signal source, in the function that
    /// writes it.
    pub sources: Vec<(usize, usize)>,
    /// The unknowns the unlimited input moves with: the column of each `partial`, in order, then those reached through
    /// `chain` alone, each once.
    pub columns: Vec<AnalogReference>,
}

/// One partial of a limit's proposed value against the value of another limit.
#[derive(Debug)]
pub(crate) struct LimitChain {
    /// The partial, in the function that writes the proposed value.
    pub partial: usize,
    /// The limit whose value it differentiates against.
    pub limit: usize,
    /// For each column of that limit, its position among the columns of the limit that reads it.
    pub columns: Vec<usize>,
}

impl LimitPlan {
    /// Whether function `function` writes this limit's proposed value or its held value.
    pub fn is_written_by(&self, function: usize) -> bool {
        self.writers().any(|writer| writer == function)
    }

    /// The functions that write this limit: of its proposed value and of its held value.
    pub fn writers(&self) -> impl Iterator<Item = usize> + use<> {
        self.proposed.into_iter().chain(self.limited).map(|(function, _)| function)
    }
}

/// One small-signal source (ABI §6.3), by its index in the small-signal source table.
#[derive(Debug)]
pub(crate) struct SourcePlan {
    /// The source's name.
    pub name: String,
    /// The source's origin.
    pub origin: String,
    /// A noise density or a stimulus phasor.
    pub kind: SmallSignalSourceKind,
    /// The function and write position of its strength: the density at byte 0 for a noise source, the real part
    /// at byte 0 and the imaginary part at byte 8 for a stimulus.
    pub strength: Option<(usize, usize)>,
}

/// One crossing (ABI §6.4), by its index in the crossing table.
#[derive(Debug)]
pub(crate) struct CrossingPlan {
    /// The crossing's name.
    pub name: String,
    /// The crossing's origin.
    pub origin: String,
    /// The event pin the crossing fires.
    pub event: EventPinIndex,
    /// The discrete slot of its time tolerance; `None`: the session's own.
    pub ttol: Option<usize>,
    /// The discrete slot of its value tolerance; `None`: the session's own.
    pub etol: Option<usize>,
    /// The function and write position of its value.
    pub value: Option<(usize, usize)>,
}

/// One value a function writes for the accept step or the host: a step bound, an operating-point variable or a
/// trace.
#[derive(Debug)]
pub(crate) struct WatchPlan {
    /// The value's name.
    pub name: String,
    /// The value's origin.
    pub origin: String,
    /// The function and write position of its value.
    pub value: Option<(usize, usize)>,
}

/// One step bound: the write of one function that bounds the next transient step (ABI §7.1, `STEP_BOUND`).
#[derive(Debug)]
pub(crate) struct StepBoundPlan {
    /// The function that writes it, in the shape's `functions`.
    pub function: FunctionIndex,
    /// Its position among the function's writes.
    pub write: WritePosition,
    /// Its name and value, as the accept step reports it.
    pub watch: WatchPlan,
}

/// One bound instance.
#[derive(Debug)]
pub(crate) struct DeviceInstancePlan {
    /// The instance path.
    pub path: String,
    /// The handle that calls the instance.
    pub handle: DeviceHandle,
    /// The analog functions the solve calls.
    pub functions: Vec<FnPlan>,
    /// One plan per term, by term index.
    pub terms: Vec<TermPlan>,
    /// One plan per limit, by limit index.
    pub limits: Vec<LimitPlan>,
    /// The functions that write limits, each after those whose limits it reads.
    pub limit_order: Vec<usize>,
    /// Per function, the limits it writes, by index: what each iteration takes after calling it.
    pub limits_written: Vec<Vec<usize>>,
    /// The limits no function writes.
    pub limits_unwritten: Vec<usize>,
    /// Whether a limit moves a value some history keeps, so that a call for values asks for partials too (`Need::asked_of`).
    pub history_through: bool,
    /// The terms whose output is kept beside the solve, each after those whose output it reads.
    pub output_order: Vec<usize>,
    /// One plan per small-signal source, by source index.
    pub sources: Vec<SourcePlan>,
    /// One plan per crossing, by crossing index.
    pub crossings: Vec<CrossingPlan>,
    /// One plan per step-bound write, in function and write order.
    pub step_bounds: Vec<StepBoundPlan>,
    /// One plan per operating-point variable, by variable index.
    pub variables: Vec<WatchPlan>,
    /// One plan per trace, by trace index.
    pub traces: Vec<WatchPlan>,
}

/// The reads a structural question is asked of: some unknowns and some discrete slots.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MarkedReads<'a> {
    /// Whether each unknown is marked; empty when none is.
    pub unknowns: &'a [bool],
    /// The marked discrete slots.
    pub slots: &'a [u32],
}

impl MarkedReads<'_> {
    /// Whether `source` is one of them.
    pub(crate) fn holds(self, source: &DevicePlanSource) -> bool {
        match source {
            DevicePlanSource::Unknown(unknown) => self.unknowns.get(*unknown).copied().unwrap_or(false),
            DevicePlanSource::Slot(slot) | DevicePlanSource::Previous(slot) => self.slots.contains(&(*slot as u32)),
            DevicePlanSource::Field { slot, .. } => self.slots.contains(slot),
            _ => false,
        }
    }
}

impl FnPlan {
    /// Whether write `write` depends on one of the reads `reads` holds for: on one the function declares a partial of the write
    /// against, or one no partial says anything of.
    fn write_reads(&self, write: usize, reads: impl Fn(&DevicePlanSource) -> bool) -> bool {
        self.write_sources(write).any(|source| reads(&source))
    }

    /// The reads write `write` depends on, as [`Self::write_reads`] judges each.
    fn write_sources(&self, write: usize) -> impl Iterator<Item = DevicePlanSource> + '_ {
        let depends = move |read: usize| {
            let mut declared = self.partial_places.iter().filter(|place| place.read == read).peekable();
            declared.peek().is_none() || !self.differentiated_writes[write] || declared.any(|place| place.write == write)
        };
        self.reads.iter().enumerate().filter(move |(read, _)| depends(*read)).map(|(_, (source, _))| *source)
    }
}

impl DeviceInstancePlan {
    /// The reads what function `function` writes at `write` depends on.
    pub(crate) fn sources_of(&self, (function, write): (usize, usize)) -> impl Iterator<Item = DevicePlanSource> + '_ {
        self.functions[function].write_sources(write)
    }

    /// Whether what function `function` writes at `write` depends on one of the reads `marked`, or on a limit that does by `limits`.
    pub(crate) fn reads_marked(&self, (function, write): (usize, usize), marked: MarkedReads<'_>, limits: &[bool]) -> bool {
        self.functions[function].write_reads(write, |source| match source {
            DevicePlanSource::Unknown(unknown) => marked.unknowns.get(*unknown).copied().unwrap_or(false),
            DevicePlanSource::Slot(slot) | DevicePlanSource::Previous(slot) => marked.slots.contains(&(*slot as u32)),
            DevicePlanSource::Field { slot, .. } => marked.slots.contains(slot),
            DevicePlanSource::LimitValue(limit) => limits[*limit],
            DevicePlanSource::TermOutput(term) => self.term_reads(&self.terms[*term], marked, limits),
            _ => false,
        })
    }

    /// By limit: whether its unlimited input depends on one of the reads `marked`, itself or through the limits it reads.
    pub(crate) fn limits_reading(&self, marked: MarkedReads<'_>) -> Vec<bool> {
        let mut reached = vec![false; self.limits.len()];
        for &function in &self.limit_order {
            for (position, limit) in self.limits.iter().enumerate() {
                if let Some(at) = limit.proposed.filter(|(writer, _)| *writer == function) {
                    reached[position] = self.reads_marked(at, marked, &reached);
                }
            }
        }
        reached
    }

    /// Whether `term` depends on one of the reads `marked`, itself or through the limits that `limits` names: in its
    /// value, its delay, or the kernel value or steady gain of its convolution.
    pub(crate) fn term_reads(&self, term: &TermPlan, marked: MarkedReads<'_>, limits: &[bool]) -> bool {
        let written = [term.value, term.delay, term.kernel.second_integral, term.kernel.steady_gain];
        written.into_iter().flatten().any(|at| self.reads_marked(at, marked, limits))
    }
}

/// The analog half of bind: every instance's analog functions, their cells'
/// sources and sinks, and the matrix pattern.
#[derive(Debug)]
pub struct AnalogPlan {
    pub(crate) instances: Vec<DeviceInstancePlan>,
    /// The byte size of each discrete slot.
    pub(crate) slots: Vec<usize>,
    /// The unknown each continuous pin read by a reaction samples, in
    /// instance, reaction and read order; `None` for ground.
    pub(crate) samples: Vec<Option<usize>>,
    pattern: Vec<(AnalogReference, AnalogReference)>,
    /// The rows of the nodes the host may hold at a voltage; none in a circuit with no such node.
    pub(crate) forces: Vec<ForceRow>,
    /// The unknowns the solver defines by their own equation, which the update test leaves out (§17.1 rule 1).
    defined_unknowns: Arc<BTreeSet<usize>>,
    /// The unknowns of the outputs of terms (ABI §6.1.3), whose rows the solver gave them: each a sum of others.
    outputs: Arc<BTreeSet<usize>>,
}


impl AnalogPlan {
    /// Binds `instances`. Fails naming the instance and the entry when a
    /// shape breaks a rule of ABI §10 or a binding does not fit its pin.
    pub fn bind(instances: Vec<AnalogInstance>, netlist: &mut AnalogNetlist) -> Result<AnalogPlan, AnalogError> {
        let mut bound = Vec::with_capacity(instances.len());
        let mut slots = Vec::new();
        let mut samples = Vec::new();
        for inst in instances {
            bound.push(Self::bind_instance(inst, netlist, &mut slots, &mut samples)?);
        }
        Self::refuse_self_reads(&bound)?;
        let mut defined_unknowns = DerivativeClassification::defined_unknowns(&bound);
        let mut seen = HashSet::new();
        let mut pattern = Vec::new();
        for inst in &bound {
            for t in &inst.terms {
                if let Some(unknown) = &t.defined {
                    defined_unknowns.extend(unknown.index());
                    if seen.insert((unknown.index(), unknown.index())) {
                        pattern.push((unknown.clone(), unknown.clone()));
                    }
                }
                let limits = t.via.iter().filter_map(|(_, held)| match held {
                    HeldRead::Limit(limit) => Some(&inst.limits[*limit]),
                    HeldRead::Source(_) | HeldRead::Output(_) => None,
                });
                let cols = t.direct.iter().map(|(_, c)| c).chain(limits.flat_map(|limit| &limit.columns));
                for col in cols {
                    for row in [&t.plus, &t.minus].into_iter().flatten() {
                        if seen.insert((row.index(), col.index())) {
                            pattern.push((row.clone(), col.clone()));
                        }
                    }
                }
            }
        }
        let slots = slots.into_iter().map(|s| s.unwrap_or(0)).collect();
        let defined_unknowns = Arc::new(defined_unknowns);
        let outputs = bound.iter().flat_map(|inst| inst.terms.iter().filter_map(|t| t.defined.as_ref()?.index())).collect();
        let outputs = Arc::new(outputs);
        Ok(AnalogPlan { instances: bound, slots, samples, pattern, forces: Vec::new(), defined_unknowns, outputs })
    }

    /// Refuses a defined output whose value reads itself, directly or through other defined outputs (ABI §6.1.3): its
    /// row would not have 1 for it. A `LAST_ACCEPTED` gives a value kept from the last point, so no read passes through one.
    fn refuse_self_reads(instances: &[DeviceInstancePlan]) -> Result<(), AnalogError> {
        for inst in instances {
            let reads = |term: &TermPlan| {
                if term.operator == TermOperator::LastAccepted { Vec::new() } else { DerivativeClassification::columns(inst, term) }
            };
            let owners: BTreeMap<usize, &TermPlan> = inst.terms.iter().filter_map(|term| Some((term.defined.as_ref()?.index()?, term))).collect();
            for (unknown, term) in &owners {
                let mut waiting = reads(term);
                let mut seen = BTreeSet::new();
                while let Some(read) = waiting.pop() {
                    if read == *unknown {
                        let detail = "reads its own output, itself or through the outputs it reads (ABI §6.1.3)";
                        return Err(AnalogError::device_entry(&inst.path, "term", &term.name, &term.origin, detail.into()));
                    }
                    if let Some(through) = owners.get(&read).filter(|_| seen.insert(read)) {
                        waiting.extend(reads(through));
                    }
                }
            }
        }
        Ok(())
    }

    /// The unknowns that only define themselves by construction, which a Newton solve takes out of the matrix it factors.
    pub fn outputs(&self) -> Arc<BTreeSet<usize>> {
        Arc::clone(&self.outputs)
    }

    /// Each defined unknown with the instance and the term it is the output of.
    pub fn definitions(&self) -> impl Iterator<Item = (usize, &str, &str)> {
        let terms = self.instances.iter().flat_map(|inst| inst.terms.iter().map(move |term| (inst, term)));
        terms.filter_map(|(inst, term)| Some((term.defined.as_ref()?.index()?, inst.path.as_str(), term.name.as_str())))
    }

    /// The plan with the rows `forces`, one per node the host may hold: the slot of each is sized and its positions
    /// join the pattern. The unknown of a row is no other term's, so no position is there already.
    pub fn with_forces(mut self, forces: Vec<ForceRow>) -> AnalogPlan {
        for force in &forces {
            if self.slots.len() <= force.slot() {
                self.slots.resize(force.slot() + 1, 0);
            }
            self.slots[force.slot()] = ForceRow::SLOT_SIZE;
            self.pattern.extend(force.positions());
        }
        self.forces = forces;
        self
    }

    /// Refuses a function that writes a `CONVOLUTION` term's kernel value, steady gain or response and
    /// reads a discrete slot that `constant` does not mark (ABI §7.3 condition 4, Annex D "Create and
    /// bind"): the owner marks the slots of parameters, session nets and nets the parameter cone writes,
    /// and a kernel is constant during an analysis. The error names the instance and the function.
    pub fn refuse_kernel_reads(&self, constant: &[bool]) -> Result<(), AnalogError> {
        for inst in &self.instances {
            for f in inst.functions.iter().filter(|f| f.kernel != KernelRole::None) {
                for (source, _) in &f.reads {
                    let slot = match *source {
                        DevicePlanSource::Slot(slot) | DevicePlanSource::Previous(slot) => slot,
                        DevicePlanSource::Field { slot, .. } => slot as usize,
                        _ => continue,
                    };
                    if !constant.get(slot).copied().unwrap_or(false) {
                        let detail = format!(
                            "describes the kernel of a CONVOLUTION term and reads discrete slot {slot}, which is no parameter, session net or \
                             net of the parameter cone: a kernel is constant during an analysis (ABI §7.3, condition 4)"
                        );
                        return Err(AnalogError::device_entry(&inst.path, "function", &f.name, &f.origin, detail));
                    }
                }
            }
        }
        Ok(())
    }

    /// The matrix positions the declared terms and partials can reach, each once.
    pub fn pattern(&self) -> Vec<(AnalogReference, AnalogReference)> {
        self.pattern.clone()
    }

    /// The unknowns the solver defines by their own equation (§17.1 rule 1).
    pub fn defined_unknowns(&self) -> Arc<BTreeSet<usize>> {
        Arc::clone(&self.defined_unknowns)
    }

    /// The number of bound instances, in the order `bind` received them.
    pub fn instances(&self) -> usize {
        self.instances.len()
    }

    /// The path of instance `i`.
    pub fn path(&self, i: usize) -> &str {
        &self.instances[i].path
    }

    /// The shape of instance `i`.
    pub fn shape(&self, i: usize) -> &RawShape<'_> {
        self.instances[i].handle.shape()
    }

    /// The shape indices of the analog functions taken from instance `i`.
    /// Kept for a host that lists the analog functions of an instance, as the plan tests do.
    pub fn analog_functions(&self, i: usize) -> Vec<u32> {
        self.instances[i].functions.iter().map(|f| f.function_index).collect()
    }
}

/// One pin as bind reads it: the owner's binding of it, and what the view says of it, enough to bind it and to name
/// it in an error.
struct BoundPin<'v> {
    /// What the owner bound the pin to.
    binding: &'v AnalogBinding,
    /// The pin's name.
    name: String,
    /// The pin's origin.
    origin: String,
    /// Which pin table the pin is in.
    table: PinTable,
    /// The byte size of a discrete pin's value; 0 for any other.
    size: usize,
}

/// The pin table a pin is a row of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PinTable {
    /// The continuous pins.
    Continuous,
    /// The discrete pins.
    Discrete,
    /// The event pins.
    Event,
}

impl PinTable {
    /// The table's name in an error.
    fn name(self) -> &'static str {
        match self {
            PinTable::Continuous => "continuous",
            PinTable::Discrete => "discrete",
            PinTable::Event => "event",
        }
    }
}

/// One instance's shape as the plan reads it: the view for what the shape says and each pin table's rows with the
/// owner's bindings. A frame is indexed by position, and every other table by its own index.
struct ShapeReading<'v, 'a> {
    /// The instance path, for errors.
    path: &'v str,
    /// The shape in the vocabulary of the specification.
    view: &'v ShapeView<'a>,
    /// The continuous pins, by `ContinuousPinIndex`.
    continuous: Vec<BoundPin<'v>>,
    /// The discrete pins, by `DiscretePinIndex`.
    discrete: Vec<BoundPin<'v>>,
    /// The event pins, by `EventPinIndex`.
    event: Vec<BoundPin<'v>>,
}

impl<'v, 'a> ShapeReading<'v, 'a> {
    /// Reads the shape `view` of `instance`, whose bindings must give one binding per row of each pin table.
    fn of(instance: &'v AnalogInstance, view: &'v ShapeView<'a>) -> Result<Self, AnalogError> {
        let path = instance.path.as_str();
        let table = |bindings: &'v [AnalogBinding], facts: Vec<(&str, &str, usize)>, table: PinTable| {
            if bindings.len() != facts.len() {
                return Err(AnalogError::device(format!("instance `{path}`: {} bindings for {} {} pins", bindings.len(), facts.len(), table.name())));
            }
            let pins = bindings.iter().zip(facts).map(|(binding, (name, origin, size))| BoundPin { binding, name: name.into(), origin: origin.into(), table, size });
            Ok(pins.collect::<Vec<_>>())
        };
        let continuous = view.continuous_pins().map(|(_, pin)| (pin.name, pin.origin, 0)).collect();
        let discrete = view.discrete_pins().map(|(_, pin)| (pin.name, pin.origin, pin.layout.size as usize)).collect();
        let event = view.event_pins().map(|(_, pin)| (pin.name, pin.origin, 0)).collect();
        Ok(Self {
            path,
            view,
            continuous: table(&instance.continuous_pins, continuous, PinTable::Continuous)?,
            discrete: table(&instance.discrete_pins, discrete, PinTable::Discrete)?,
            event: table(&instance.event_pins, event, PinTable::Event)?,
        })
    }

    /// The continuous pin at `pin`.
    fn continuous(&self, pin: ContinuousPinIndex) -> Result<&BoundPin<'v>, AnalogError> {
        self.continuous.get(pin.position() as usize).ok_or_else(|| self.outside("continuous pin", pin.position()))
    }

    /// The discrete pin at `pin`.
    fn discrete(&self, pin: DiscretePinIndex) -> Result<&BoundPin<'v>, AnalogError> {
        self.discrete.get(pin.position() as usize).ok_or_else(|| self.outside("discrete pin", pin.position()))
    }

    /// The event pin at `pin`.
    fn event(&self, pin: EventPinIndex) -> Result<&BoundPin<'v>, AnalogError> {
        self.event.get(pin.position() as usize).ok_or_else(|| self.outside("event pin", pin.position()))
    }

    /// Every pin: the continuous table, then the discrete, then the event table.
    fn pins(&self) -> impl Iterator<Item = &BoundPin<'v>> {
        self.continuous.iter().chain(&self.discrete).chain(&self.event)
    }

    /// The error of an entry past its table.
    fn outside(&self, what: &str, index: u32) -> AnalogError {
        AnalogError::device(format!("instance `{}`: {what} {index} is outside its shape", self.path))
    }

    /// The slot a tolerance or bound names: the binding of its discrete pin; `None` for the session's own.
    fn slot(&self, source: ToleranceSource) -> Result<Option<usize>, AnalogError> {
        let ToleranceSource::Pin(pin) = source else { return Ok(None) };
        Ok(match self.discrete(pin)?.binding {
            AnalogBinding::Discrete(slot) => Some(*slot as usize),
            _ => None,
        })
    }

    /// The index of a limit a read or a write names, checked against the limit table.
    fn limit(&self, index: u32) -> Result<usize, AnalogError> {
        let length = self.view.tables().limits.len();
        ((index as usize) < length).then_some(index as usize).ok_or_else(|| self.outside("limit", index))
    }

    /// The index of a small-signal source a read or a write names, checked against its table.
    fn source(&self, index: u32) -> Result<usize, AnalogError> {
        let length = self.view.tables().small_signal_sources.len();
        ((index as usize) < length).then_some(index as usize).ok_or_else(|| self.outside("small-signal source", index))
    }

    /// The index of a term a read names, checked against the term table.
    fn term(&self, index: u32) -> Result<usize, AnalogError> {
        let length = self.view.tables().terms.len();
        ((index as usize) < length).then_some(index as usize).ok_or_else(|| self.outside("term", index))
    }

    /// The held value a read of a limit's or a small-signal source's value or of a term's output names; `None` for any other read.
    fn held(&self, read: Read) -> Result<Option<HeldRead>, AnalogError> {
        Ok(match read.aspect() {
            Aspect::LimitValue => Some(HeldRead::Limit(self.limit(read.index())?)),
            Aspect::SmallSignalSourceValue => Some(HeldRead::Source(self.source(read.index())?)),
            Aspect::TermOutput => Some(HeldRead::Output(self.term(read.index())?)),
            _ => None,
        })
    }
}

impl AnalogPlan {
    /// The column a read reaches: the unknown of a continuous pin or of a defined output; `None` for ground and for any other read.
    fn column(reading: &ShapeReading<'_, '_>, terms: &[TermPlan], read: Read) -> Result<Option<AnalogReference>, AnalogError> {
        if read.aspect() == Aspect::TermOutput {
            return Ok(terms[reading.term(read.index())?].defined.clone());
        }
        if read.aspect() != Aspect::ContinuousPinValue {
            return Ok(None);
        }
        Ok(match reading.continuous(ContinuousPinIndex::at(read.index()))?.binding {
            AnalogBinding::Unknown(r) if r.index().is_some() => Some(r.clone()),
            _ => None,
        })
    }

    /// The source of the read `read` of function `specification`.
    fn source(reading: &ShapeReading<'_, '_>, terms: &[TermPlan], specification: &FunctionSpecification<'_>, read: Read) -> Result<DevicePlanSource, AnalogError> {
        let (aspect, index) = (read.aspect(), read.index());
        let pin = match aspect {
            Aspect::ContinuousPinValue => reading.continuous(ContinuousPinIndex::at(index))?,
            Aspect::DiscretePinValue | Aspect::DiscretePinPrevious | Aspect::DiscretePinChanged => reading.discrete(DiscretePinIndex::at(index))?,
            Aspect::EventPinFired => reading.event(EventPinIndex::at(index))?,
            Aspect::LimitPrevious => return Ok(DevicePlanSource::LimitPrevious(reading.limit(index)?)),
            Aspect::LimitAge => return Ok(DevicePlanSource::LimitAge(reading.limit(index)?)),
            Aspect::LimitValue | Aspect::LimitProposed => return Ok(DevicePlanSource::LimitValue(reading.limit(index)?)),
            Aspect::SmallSignalSourceValue => return reading.source(index).map(|_| DevicePlanSource::Zero),
            Aspect::TermKernelLag => return reading.term(index).map(|_| DevicePlanSource::KernelLag),
            Aspect::TermOutput => {
                let term = reading.term(index)?;
                let defined = terms[term].defined.as_ref().and_then(AnalogReference::index);
                return Ok(defined.map_or(DevicePlanSource::TermOutput(term), DevicePlanSource::Unknown));
            }
            other => {
                let ambient = AmbientRead::of(other).ok_or_else(|| {
                    AnalogError::device_entry(reading.path, "function", specification.name, specification.origin, format!("reads {other:?}, which no solve supplies"))
                })?;
                return Ok(DevicePlanSource::Ambient(ambient));
            }
        };
        let slot = match pin.binding {
            AnalogBinding::Discrete(s) => *s as usize,
            // a param whose change is read has a net of its own
            AnalogBinding::Field { slot, offset, .. } => return Ok(DevicePlanSource::Field { slot: *slot, offset: *offset }),
            AnalogBinding::Unknown(r) => return Ok(r.index().map_or(DevicePlanSource::Zero, DevicePlanSource::Unknown)),
            AnalogBinding::Ground => return Ok(DevicePlanSource::Zero),
            AnalogBinding::Absent if pin.table == PinTable::Continuous => {
                return Err(AnalogError::device_entry(
                    reading.path,
                    "function",
                    specification.name,
                    specification.origin,
                    format!("reads continuous pin `{}`, which is bound to no unknown", pin.name),
                ));
            }
            AnalogBinding::Absent => return Ok(DevicePlanSource::Zero),
        };
        if aspect == Aspect::DiscretePinPrevious { Ok(DevicePlanSource::Previous(slot)) } else { Ok(DevicePlanSource::Slot(slot)) }
    }

    /// Binds one instance, whose handle's shape the caller validated at `create` (ABI §8.2): resolves its terms, pins, analog tables and functions.
    fn bind_instance(
        inst: AnalogInstance,
        netlist: &mut AnalogNetlist,
        slots: &mut Vec<Option<usize>>,
        samples: &mut Vec<Option<usize>>,
    ) -> Result<DeviceInstancePlan, AnalogError> {
        let shape = inst.handle.shape();
        let view = ShapeView::of(shape).map_err(|e| AnalogError::device(format!("instance `{}`: {e}", inst.path)))?;
        let reading = ShapeReading::of(&inst, &view)?;
        // Terms first, so a target bound to a discrete net is named by its term.
        let mut terms = Self::bind_terms(&reading)?;
        Self::bind_pins(&reading, netlist, slots)?;
        Self::define_outputs(&reading, &mut terms, netlist);
        Self::sample_reactions(&reading, &terms, samples)?;
        let mut tables = InstanceTables {
            terms,
            limits: Self::bind_limits(&reading),
            sources: Self::bind_sources(&reading),
            crossings: Self::bind_crossings(&reading)?,
            step_bounds: Self::bind_step_bounds(&reading),
            variables: reading.view.operating_point_variables().map(|(_, v)| WatchPlan::unwritten(v.name, v.origin)).collect(),
            traces: reading.view.traces().map(|(_, t)| WatchPlan::unwritten(t.name, t.origin)).collect(),
            function_names: Vec::new(),
        };
        let functions = Self::bind_functions(&mut tables, &reading)?;
        let limit_order = tables.order_limits(&reading, &functions)?;
        let output_order = tables.order_outputs(&reading, &functions)?;
        if functions.is_empty() {
            tables = InstanceTables::default();
        }
        let InstanceTables { terms, limits, sources, crossings, step_bounds, variables, traces, .. } = tables;
        let AnalogInstance { path, handle, .. } = inst;
        let written_by = |function| (0..limits.len()).filter(|limit| limits[*limit].is_written_by(function)).collect();
        let limits_written = (0..functions.len()).map(written_by).collect();
        let limits_unwritten = (0..limits.len()).filter(|limit| limits[*limit].writers().next().is_none()).collect();
        let history = [TermOperator::Delay, TermOperator::Convolution, TermOperator::LastAccepted];
        let history_through = terms.iter().any(|term| history.contains(&term.operator) && !term.via.is_empty());
        Ok(DeviceInstancePlan { path, handle, functions, limit_order, limits_written, limits_unwritten, history_through, output_order, terms, limits, sources, crossings, step_bounds, variables, traces })
    }

    /// The terminals: one plan per term of the shape, its two targets resolved to rows.
    fn bind_terms(reading: &ShapeReading<'_, '_>) -> Result<Vec<TermPlan>, AnalogError> {
        let mut terms = Vec::new();
        for (_, t) in reading.view.terms() {
            let side = |which: &str, end: TermEnd| -> Result<Option<AnalogReference>, AnalogError> {
                let TermEnd::Pin(pin) = end else { return Ok(None) };
                let pin = reading.continuous(pin)?;
                match pin.binding {
                    AnalogBinding::Unknown(r) if r.index().is_some() => Ok(Some(r.clone())),
                    AnalogBinding::Unknown(_) | AnalogBinding::Ground => Ok(None),
                    b => Err(AnalogError::device_entry(
                        reading.path,
                        "term",
                        t.name,
                        t.origin,
                        format!("{which} is pin `{}`, bound to {b:?}: a term targets an unknown", pin.name),
                    )),
                }
            };
            let plus = side("plus", t.positive)?;
            let minus = side("minus", t.negative)?;
            terms.push(TermPlan {
                name: t.name.into(),
                origin: t.origin.into(),
                operator: t.operator,
                unlinked: t.positive == TermEnd::Ground && t.negative == TermEnd::Ground,
                defined: None,
                plus,
                minus,
                value: None,
                delay: None,
                max: reading.slot(t.maximum_delay)?,
                interpolation: t.interpolation,
                abstol: reading.slot(t.state_tolerance)?,
                kernel: KernelPlan {
                    relative_tolerance: reading.slot(t.compaction_relative_tolerance)?,
                    absolute_tolerance: reading.slot(t.compaction_absolute_tolerance)?,
                    ..KernelPlan::default()
                },
                direct: Vec::new(),
                via: Vec::new(),
            });
        }
        Ok(terms)
    }

    /// The pins: each binding fits its pin's kind, an unknown is one the netlist holds, and a discrete
    /// slot has one size across every pin that binds it.
    fn bind_pins(reading: &ShapeReading<'_, '_>, netlist: &AnalogNetlist, slots: &mut Vec<Option<usize>>) -> Result<(), AnalogError> {
        let path = reading.path;
        for pin in reading.pins() {
            let b = pin.binding;
            let fits = match b {
                AnalogBinding::Unknown(r) => {
                    if r.index().is_some() && netlist.variable_for(r).is_none() {
                        return Err(AnalogError::device_entry(
                            path,
                            "pin",
                            &pin.name,
                            &pin.origin,
                            format!("bound to an unknown the netlist does not hold: {r:?}"),
                        ));
                    }
                    pin.table == PinTable::Continuous
                }
                AnalogBinding::Ground => pin.table == PinTable::Continuous,
                AnalogBinding::Discrete(slot) if pin.table == PinTable::Discrete => {
                    let (slot, size) = (*slot as usize, pin.size);
                    if slots.len() <= slot {
                        slots.resize(slot + 1, None);
                    }
                    match slots[slot] {
                        Some(other) if other != size => {
                            return Err(AnalogError::device_entry(
                                path,
                                "pin",
                                &pin.name,
                                &pin.origin,
                                format!("{size} bytes on discrete slot {slot}, which another pin binds with {other} (P4)"),
                            ));
                        }
                        _ => slots[slot] = Some(size),
                    }
                    true
                }
                AnalogBinding::Discrete(_) => false,
                AnalogBinding::Field { slot, offset, size } if pin.table == PinTable::Discrete => {
                    let (slot, offset, size) = (*slot as usize, *offset as usize, *size as usize);
                    if slots.len() <= slot {
                        slots.resize(slot + 1, None);
                    }
                    let held = *slots[slot].get_or_insert(size);
                    held == size && offset + pin.size <= size
                }
                AnalogBinding::Field { .. } => false,
                AnalogBinding::Absent => true,
            };
            if !fits {
                let what = if pin.table == PinTable::Continuous { "continuous" } else { "discrete" };
                return Err(AnalogError::device_entry(path, "pin", &pin.name, &pin.origin, format!("a {what} pin bound to {b:?}")));
            }
        }
        Ok(())
    }

    /// The continuous pins the digital side's reactions read (ABI §8.5), appended to `samples`.
    fn sample_reactions(reading: &ShapeReading<'_, '_>, terms: &[TermPlan], samples: &mut Vec<Option<usize>>) -> Result<(), AnalogError> {
        for (_, reaction) in reading.view.reactions() {
            for typed in &reaction.reads {
                if !matches!(typed.read.aspect(), Aspect::ContinuousPinValue | Aspect::TermOutput) {
                    continue;
                }
                samples.push(Self::column(reading, terms, typed.read)?.and_then(|column| column.index()));
            }
        }
        Ok(())
    }

    /// Gives its unknown to each term that names no pin and whose output a solve reads (ABI §6.1.3): a reaction, or an analog
    /// function a solve calls. A function that writes the value of such a term is one of those, so the terms are found
    /// until no more are.
    fn define_outputs(reading: &ShapeReading<'_, '_>, terms: &mut [TermPlan], netlist: &mut AnalogNetlist) {
        let outputs_read = |reads: &[TypedRead]| {
            let outputs = reads.iter().filter(|typed| typed.read.aspect() == Aspect::TermOutput);
            outputs.map(|typed| typed.read.index() as usize).collect::<Vec<_>>()
        };
        let mut defined: BTreeSet<usize> = reading.view.reactions().flat_map(|(_, reaction)| outputs_read(&reaction.reads)).collect();
        let analog: Vec<&FunctionSpecification<'_>> =
            reading.view.functions().map(|(_, specification)| specification).filter(|specification| FunctionKind::of(specification) == FunctionKind::Analog).collect();
        loop {
            let solving = analog.iter().filter(|specification| Self::is_run_by_a_solve(reading, specification, terms, &defined));
            let found: Vec<usize> = solving.flat_map(|specification| outputs_read(&specification.reads)).filter(|term| !defined.contains(term)).collect();
            if found.is_empty() {
                break;
            }
            defined.extend(found);
        }
        for position in defined {
            let Some(term) = terms.get_mut(position).filter(|term| term.unlinked) else { continue };
            let unknown = netlist.connect_branch(BranchIdentifier::new(reading.path, term.name.clone()));
            term.defined = Some(unknown.clone());
            term.minus = Some(unknown);
            term.unlinked = false;
        }
    }

    /// Whether a solve calls `specification` when the outputs of `defined` are unknowns: it writes something besides what is
    /// computed at a solution found (operating-point variables, noise strengths and the terms in no equation), or it writes
    /// nothing and is called for its fault.
    fn is_run_by_a_solve(reading: &ShapeReading<'_, '_>, specification: &FunctionSpecification<'_>, terms: &[TermPlan], defined: &BTreeSet<usize>) -> bool {
        let after = |typed: &TypedWrite| {
            let index = typed.write.index() as usize;
            match typed.write.aspect() {
                Aspect::OperatingPointVariableValue => true,
                Aspect::SmallSignalSourceStrength => reading.view.tables().small_signal_sources.get(index).is_some_and(|source| source.kind == SmallSignalSourceKind::Noise),
                Aspect::TermValue | Aspect::TermDelay | Aspect::TermKernelValue | Aspect::TermSteadyGain | Aspect::TermResponse => {
                    !defined.contains(&index) && terms.get(index).is_some_and(|term| term.unlinked)
                }
                _ => false,
            }
        };
        specification.writes.is_empty() || !specification.writes.iter().all(after)
    }

    /// The crossings: one plan per crossing of the shape, by crossing index, its tolerances resolved to slots.
    fn bind_crossings(reading: &ShapeReading<'_, '_>) -> Result<Vec<CrossingPlan>, AnalogError> {
        let mut crossings = Vec::new();
        for (_, c) in reading.view.crossings() {
            let event = reading.event(c.event_pin).map(|_| c.event_pin)?;
            crossings.push(CrossingPlan {
                name: c.name.into(),
                origin: c.origin.into(),
                event,
                ttol: reading.slot(c.time_tolerance)?,
                etol: reading.slot(c.value_tolerance)?,
                value: None,
            });
        }
        Ok(crossings)
    }

    /// The step bounds: one per `STEP_BOUND` write, in function and write order. A step bound is no row of a table:
    /// it is named by its function and its write position, at the function's origin, which E0509 reports.
    fn bind_step_bounds(reading: &ShapeReading<'_, '_>) -> Vec<StepBoundPlan> {
        let mut step_bounds = Vec::new();
        for (function, specification) in reading.view.functions() {
            for (position, typed) in specification.writes.iter().enumerate() {
                if typed.write.aspect() == Aspect::StepBound {
                    let name = format!("step_bound:{}:{position}", specification.name);
                    let watch = WatchPlan::unwritten(&name, specification.origin);
                    step_bounds.push(StepBoundPlan { function, write: WritePosition::at(position as u32), watch });
                }
            }
        }
        step_bounds
    }

    /// The limits: one plan per limit of the shape, by limit index, its writes filled in by the functions.
    fn bind_limits(reading: &ShapeReading<'_, '_>) -> Vec<LimitPlan> {
        let plan = |l: &LimitSpecification<'_>| LimitPlan { name: l.name.into(), origin: l.origin.into(), proposed: None, limited: None, partial: Vec::new(), chain: Vec::new(), sources: Vec::new(), columns: Vec::new() };
        reading.view.limits().map(|(_, l)| plan(l)).collect()
    }

    /// The small-signal sources: one plan per source of the shape, by source index, its strength filled in by the
    /// functions.
    fn bind_sources(reading: &ShapeReading<'_, '_>) -> Vec<SourcePlan> {
        let plan = |s: &SmallSignalSourceSpecification<'_>| SourcePlan { name: s.name.into(), origin: s.origin.into(), kind: s.kind, strength: None };
        reading.view.small_signal_sources().map(|(_, s)| plan(s)).collect()
    }

    /// The analog functions of the shape, in order; each one also records in `tables` what it writes
    /// and the partials it declares.
    fn bind_functions(tables: &mut InstanceTables, reading: &ShapeReading<'_, '_>) -> Result<Vec<FnPlan>, AnalogError> {
        let mut functions = Vec::new();
        for (function, specification) in reading.view.functions() {
            if FunctionKind::of(specification) != FunctionKind::Analog {
                continue;
            }
            tables.claim_writes(reading, function, specification, functions.len())?;
            tables.link_partials(reading, specification)?;
            functions.push(Self::bind_function(reading, &tables.terms, function, specification)?);
        }
        Ok(functions)
    }

    /// The plan of analog function `function` of a shape whose terms are `terms`: where each read comes from, how long each
    /// write is, which partials a Newton solve seeds, and what the function is needed for.
    fn bind_function(reading: &ShapeReading<'_, '_>, terms: &[TermPlan], function: FunctionIndex, specification: &FunctionSpecification<'_>) -> Result<FnPlan, AnalogError> {
        let mut reads = Vec::with_capacity(specification.reads.len());
        let mut discrete_reads = Vec::with_capacity(specification.reads.len());
        for typed in &specification.reads {
            reads.push((Self::source(reading, terms, specification, typed.read)?, typed.byte_length as usize));
            let aspect = typed.read.aspect();
            let discrete = matches!(aspect, Aspect::DiscretePinValue | Aspect::DiscretePinPrevious | Aspect::DiscretePinChanged);
            let pin = DiscretePinIndex::at(typed.read.index());
            discrete_reads.push(if discrete { reading.discrete(pin).map(|_| Some(pin))? } else { None });
        }
        let mut seed = Vec::with_capacity(specification.partials.len());
        let mut partial_places = Vec::with_capacity(specification.partials.len());
        for partial in &specification.partials {
            let missing = || reading.outside("partial of function", function.position());
            let read = specification.reads.get(partial.read.position() as usize).ok_or_else(missing)?.read;
            specification.writes.get(partial.write.position() as usize).ok_or_else(missing)?;
            let wanted = matches!(read.aspect(), Aspect::ContinuousPinValue | Aspect::LimitValue | Aspect::SmallSignalSourceValue | Aspect::TermOutput);
            seed.push(u8::from(wanted));
            partial_places.push(PartialPlace {
                write: partial.write.position() as usize,
                write_byte: partial.write_offset as usize,
                read: partial.read.position() as usize,
                read_byte: partial.read_offset as usize,
            });
        }
        let writes = |wanted: &[Aspect]| specification.writes.iter().any(|typed| wanted.contains(&typed.write.aspect()));
        let limits = writes(&[Aspect::LimitProposed, Aspect::LimitValue]);
        let source_writes = |kind: SmallSignalSourceKind| {
            specification.writes.iter().any(|typed| {
                typed.write.aspect() == Aspect::SmallSignalSourceStrength
                    && reading.view.tables().small_signal_sources.get(typed.write.index() as usize).is_some_and(|source| source.kind == kind)
            })
        };
        let differentiated_writes = specification.writes.iter().map(|typed| match typed.write.aspect() {
            Aspect::TermValue => terms.get(typed.write.index() as usize).is_some_and(|term| term.operator != TermOperator::LastAccepted && (!term.unlinked || term.keeps_output())),
            aspect => matches!(aspect, Aspect::LimitProposed | Aspect::CrossingValue),
        });
        let differentiated_writes = differentiated_writes.collect();
        let mut written_terms = specification.writes.iter().filter(|typed| typed.write.aspect() == Aspect::TermValue).peekable();
        let has_terms = written_terms.peek().is_some();
        let unlinked = has_terms && written_terms.all(|typed| terms.get(typed.write.index() as usize).is_some_and(|term| term.unlinked));
        let term_aspects = [Aspect::TermValue, Aspect::TermDelay, Aspect::TermKernelValue, Aspect::TermSteadyGain];
        let output = specification.writes.iter().any(|typed| {
            term_aspects.contains(&typed.write.aspect()) && terms.get(typed.write.index() as usize).is_some_and(TermPlan::keeps_output)
        });
        let mut traces = Vec::new();
        for (position, typed) in specification.writes.iter().enumerate() {
            if typed.write.aspect() == Aspect::TraceRecord {
                let trace = typed.write.index();
                if trace as usize >= reading.view.tables().traces.len() {
                    return Err(reading.outside("trace", trace));
                }
                traces.push((position, trace as usize));
            }
        }
        Ok(FnPlan {
            function_index: function.position(),
            name: specification.name.into(),
            origin: specification.origin.into(),
            layout: ReadLayout::of(&reads),
            reads,
            write_lengths: specification.writes.iter().map(|typed| typed.byte_length as usize).collect(),
            unseeded: vec![0; seed.len()],
            seed,
            rows: limits || (has_terms && !unlinked) || FunctionKind::is_called_for_itself(specification.writes.iter().map(|typed| typed.write.aspect())),
            unlinked,
            output,
            limits,
            stimulus: source_writes(SmallSignalSourceKind::Stimulus),
            noise: source_writes(SmallSignalSourceKind::Noise),
            watch: writes(&[Aspect::CrossingValue, Aspect::OperatingPointVariableValue, Aspect::StepBound]),
            observes: !specification.writes.is_empty() && specification.writes.iter().all(|typed| typed.write.aspect() == Aspect::OperatingPointVariableValue),
            kernel: KernelRole::of(specification),
            traces,
            discrete_reads,
            partial_places,
            differentiated_writes,
        })
    }
}

impl WatchPlan {
    /// A value no function has written yet.
    fn unwritten(name: &str, origin: &str) -> WatchPlan {
        WatchPlan { name: name.into(), origin: origin.into(), value: None }
    }
}

/// The analog tables of one instance while its functions are taken: each function records in them the writes it
/// makes and the partials it declares.
#[derive(Default)]
struct InstanceTables {
    /// One plan per term of the shape.
    terms: Vec<TermPlan>,
    /// One plan per limit of the shape.
    limits: Vec<LimitPlan>,
    /// One plan per small-signal source of the shape.
    sources: Vec<SourcePlan>,
    /// One plan per crossing of the shape.
    crossings: Vec<CrossingPlan>,
    /// One plan per step-bound write of the shape.
    step_bounds: Vec<StepBoundPlan>,
    /// One plan per operating-point variable of the shape.
    variables: Vec<WatchPlan>,
    /// One plan per trace of the shape.
    traces: Vec<WatchPlan>,
    /// The name of each analog function taken so far, in order: what an error names a function by.
    function_names: Vec<String>,
}

impl InstanceTables {
    /// The functions that write limits, each after the ones that write a limit it reads, so that it reads the values of the
    /// same iteration (ABI §6.2); fills the columns of each limit in that order. Functions that read each other's limits, or
    /// one that reads a limit it writes, are refused by name.
    fn order_limits(&mut self, reading: &ShapeReading<'_, '_>, functions: &[FnPlan]) -> Result<Vec<usize>, AnalogError> {
        let mut waiting: Vec<usize> = functions.iter().enumerate().filter(|(_, function)| function.limits).map(|(position, _)| position).collect();
        let mut order = Vec::with_capacity(waiting.len());
        while !waiting.is_empty() {
            let is_ready = |function: &usize| {
                functions[*function].reads.iter().all(|(source, _)| match source {
                    DevicePlanSource::LimitValue(limit) => self.limits[*limit].writers().all(|writer| !waiting.contains(&writer)),
                    _ => true,
                })
            };
            let Some(next) = waiting.iter().position(is_ready) else {
                let function = &functions[waiting[0]];
                let detail = "reads the value of a limit that is written only after it: its own, or one of a function that reads its limits (ABI §6.2)";
                return Err(AnalogError::device_entry(reading.path, "function", &function.name, &function.origin, detail.into()));
            };
            let function = waiting.remove(next);
            self.link_columns(function);
            order.push(function);
        }
        Ok(order)
    }

    /// The terms whose output is kept beside the solve, each after the ones whose output its functions read. Terms that read each
    /// other's output are refused by name.
    fn order_outputs(&self, reading: &ShapeReading<'_, '_>, functions: &[FnPlan]) -> Result<Vec<usize>, AnalogError> {
        let mut waiting: Vec<usize> = self.terms.iter().enumerate().filter(|(_, term)| term.keeps_output()).map(|(position, _)| position).collect();
        let mut order = Vec::with_capacity(waiting.len());
        while !waiting.is_empty() {
            let is_ready = |position: &usize| {
                let term = &self.terms[*position];
                let writers = [term.value, term.delay, term.kernel.steady_gain].into_iter().flatten();
                writers.flat_map(|(function, _)| &functions[function].reads).all(|(source, _)| !matches!(source, DevicePlanSource::TermOutput(read) if waiting.contains(read)))
            };
            let Some(next) = waiting.iter().position(is_ready) else {
                let term = &self.terms[waiting[0]];
                return Err(AnalogError::device_entry(reading.path, "term", &term.name, &term.origin, "reads its own output, itself or through the terms it reads (ABI §6.1)".into()));
            };
            order.push(waiting.remove(next));
        }
        Ok(order)
    }

    /// Fills the columns of the limits that `function` writes; those of every limit they read are filled.
    fn link_columns(&mut self, function: usize) {
        for limit in 0..self.limits.len() {
            if !self.limits[limit].is_written_by(function) {
                continue;
            }
            let mut columns: Vec<AnalogReference> = self.limits[limit].partial.iter().map(|(_, column)| column.clone()).collect();
            let mut chain = std::mem::take(&mut self.limits[limit].chain);
            for link in &mut chain {
                link.columns.clear();
                for column in &self.limits[link.limit].columns {
                    let known = columns.iter().position(|listed| listed.index() == column.index());
                    link.columns.push(known.unwrap_or(columns.len()));
                    if known.is_none() {
                        columns.push(column.clone());
                    }
                }
            }
            self.limits[limit].chain = chain;
            self.limits[limit].columns = columns;
        }
    }

    /// Records that function `function` (the `fi`th analog one) writes what `specification` lists: each write, by
    /// its position, fills the row of the table it names; a facet written twice is an error.
    fn claim_writes(&mut self, reading: &ShapeReading<'_, '_>, function: FunctionIndex, specification: &FunctionSpecification<'_>, fi: usize) -> Result<(), AnalogError> {
        self.function_names.push(specification.name.to_string());
        for (position, typed) in specification.writes.iter().enumerate() {
            let at = Some((fi, position));
            let index = typed.write.index();
            let outside = |what: &str| reading.outside(what, index);
            match typed.write.aspect() {
                Aspect::LimitProposed => {
                    let limit = &mut self.limits[reading.limit(index)?];
                    Self::claim(&self.function_names, &mut limit.proposed, at, "proposed value")
                        .map_err(|detail| AnalogError::device_entry(reading.path, "limit", &limit.name, &limit.origin, detail))?;
                }
                Aspect::LimitValue => {
                    let limit = &mut self.limits[reading.limit(index)?];
                    Self::claim(&self.function_names, &mut limit.limited, at, "value")
                        .map_err(|detail| AnalogError::device_entry(reading.path, "limit", &limit.name, &limit.origin, detail))?;
                }
                Aspect::SmallSignalSourceStrength => self.claim_strength(reading, index, at)?,
                Aspect::TermDelay => {
                    let term = self.terms.get_mut(index as usize).ok_or_else(|| outside("term"))?;
                    Self::claim(&self.function_names, &mut term.delay, at, "delay")
                        .map_err(|detail| AnalogError::device_entry(reading.path, "term", &term.name, &term.origin, detail))?;
                }
                Aspect::TermKernelValue => self.terms.get_mut(index as usize).ok_or_else(|| outside("term"))?.kernel.second_integral = at,
                Aspect::TermSteadyGain => self.terms.get_mut(index as usize).ok_or_else(|| outside("term"))?.kernel.steady_gain = at,
                Aspect::TermResponse => self.terms.get_mut(index as usize).ok_or_else(|| outside("term"))?.kernel.response = at,
                Aspect::TermValue => {
                    let term = self.terms.get_mut(index as usize).ok_or_else(|| outside("term"))?;
                    Self::claim(&self.function_names, &mut term.value, at, "value")
                        .map_err(|detail| AnalogError::device_entry(reading.path, "term", &term.name, &term.origin, detail))?;
                }
                Aspect::CrossingValue => {
                    let crossing = self.crossings.get_mut(index as usize).ok_or_else(|| outside("crossing"))?;
                    Self::claim(&self.function_names, &mut crossing.value, at, "value")
                        .map_err(|detail| AnalogError::device_entry(reading.path, "crossing", &crossing.name, &crossing.origin, detail))?;
                }
                Aspect::OperatingPointVariableValue => {
                    let variable = self.variables.get_mut(index as usize).ok_or_else(|| outside("variable"))?;
                    Self::claim(&self.function_names, &mut variable.value, at, "value")
                        .map_err(|detail| AnalogError::device_entry(reading.path, "operating-point variable", &variable.name, &variable.origin, detail))?;
                }
                Aspect::StepBound => self.claim_step_bound(function, WritePosition::at(position as u32), at),
                _ => {}
            }
        }
        Ok(())
    }

    /// Records `at` as the one writer of a written facet, whose function is the last of `function_names`; a second
    /// write is refused, naming the facet and both functions (ABI §10, one writer per written facet).
    fn claim(function_names: &[String], writer: &mut Option<(usize, usize)>, at: Option<(usize, usize)>, facet: &str) -> Result<(), String> {
        if let Some((first, _)) = *writer {
            let second = function_names.last().map_or("", String::as_str);
            return Err(format!("its {facet} is written by two functions, `{}` and `{second}` (ABI §10, one writer per written facet)", function_names[first]));
        }
        *writer = at;
        Ok(())
    }

    /// Records that function writes the strength of the small-signal source `index` at `at`.
    fn claim_strength(&mut self, reading: &ShapeReading<'_, '_>, index: u32, at: Option<(usize, usize)>) -> Result<(), AnalogError> {
        let source = &mut self.sources[reading.source(index)?];
        Self::claim(&self.function_names, &mut source.strength, at, "strength")
            .map_err(|detail| AnalogError::device_entry(reading.path, "small-signal source", &source.name, &source.origin, detail))
    }

    /// Records the function and write position of the step bound that function `function` writes at `write`.
    fn claim_step_bound(&mut self, function: FunctionIndex, write: WritePosition, at: Option<(usize, usize)>) {
        if let Some(step_bound) = self.step_bounds.iter_mut().find(|step_bound| (step_bound.function, step_bound.write) == (function, write)) {
            step_bound.watch.value = at;
        }
    }

    /// Records the partials of a function: a partial of a term's value against a continuous pin is a direct column,
    /// against a limit's or a small-signal source's value a `via`; a partial of a limit's proposed value is one of
    /// its columns, a link of its chain when it is against another limit's value, or one of its sources. A partial is
    /// addressed by its position.
    fn link_partials(&mut self, reading: &ShapeReading<'_, '_>, specification: &FunctionSpecification<'_>) -> Result<(), AnalogError> {
        for (seed, partial) in specification.partials.iter().enumerate() {
            let missing = || reading.outside("partial of function", seed as u32);
            let read = specification.reads.get(partial.read.position() as usize).ok_or_else(missing)?.read;
            let write = specification.writes.get(partial.write.position() as usize).ok_or_else(missing)?.write;
            let column = AnalogPlan::column(reading, &self.terms, read)?;
            let held = reading.held(read)?;
            match write.aspect() {
                Aspect::TermValue => {
                    let term = &mut self.terms[write.index() as usize];
                    if let Some(column) = column {
                        term.direct.push((seed, column));
                    } else if let Some(held) = held {
                        term.via.push((seed, held));
                    }
                }
                Aspect::LimitProposed => {
                    let limit = &mut self.limits[reading.limit(write.index())?];
                    if let Some(column) = column {
                        limit.partial.push((seed, column));
                    } else {
                        match held {
                            Some(HeldRead::Limit(read)) => limit.chain.push(LimitChain { partial: seed, limit: read, columns: Vec::new() }),
                            Some(HeldRead::Source(source)) => limit.sources.push((seed, source)),
                            // no function of a solve reads an output (ABI §7.3, condition 6)
                            Some(HeldRead::Output(_)) | None => {}
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
