//! The difference of one call of a device, a reaction or a definition: it is called again with its real reads moved forth and back
//! along their tangents, and half the difference of what it gives over the step is the derivative of that. What a call gives must
//! be the same but for its reals; where it is not, nothing it gives has a derivative.
//!
//! A difference over a jump or a corner is a number and no derivative: [`CentralDifference`] tells them from a slope, one real at a
//! time, by several steps, shorter and longer. A step so long that the call gives something else tells nothing. What a call rounds has none either ([`rounding`](super::rounding)).
//!
//! A read with no derivative may be another value altogether after any move of the param, so no step of it proves anything: the
//! call may then give anything else, and nothing it gives has a derivative.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::ops::Range;

use piperine_abi::difference::{CentralDifference, MovedFunction, MovedRead};
use piperine_abi::shape::specification::Aspect;

use crate::error::DigitalError;
use crate::net::DigitalNetId;
use crate::plan::{DigitalBinding, DigitalPlan};
use crate::reading::{CellReading, CellSource, PinAspect};
use crate::run::Planned;
use crate::store::Store;
use crate::tick::DigitalTick;

use super::held::{DifferenceRounding, ParamTangents};
use super::leaves::{RealBytes, RealPlace, RealTable};
use super::rounding::{RoundedCall, RoundedWrite};
use super::{RealTangent, TangentCause};

/// A real a call reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum MovedSource {
    /// A real of a net.
    Net {
        /// The real.
        place: RealPlace,
        /// Whether it is the one before the net's last change.
        previous: bool,
    },
    /// A sample of a continuous quantity, by its position.
    Sample(u32),
    /// The time of the instant.
    Time,
}

/// What a call reads that moves with one param.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CallReads {
    /// The derivatives of the reals that move, each once.
    moved: BTreeMap<MovedSource, f64>,
    /// Why something it reads may be another value after any move of the param.
    doubt: Option<TangentCause>,
    /// The positions of the reads that move or may be another value, in order.
    cells: Vec<u32>,
}

impl CallReads {
    /// Adds what the read at `position` says of itself.
    fn join(&mut self, position: usize, read: CallReads) {
        if !read.is_still() {
            self.cells.push(position as u32);
        }
        self.moved.extend(read.moved);
        self.doubt = self.doubt.or(read.doubt);
    }

    /// The positions of the reads that move or may be another value, in order.
    pub(crate) fn moving_cells(&self) -> &[u32] {
        &self.cells
    }

    /// Adds a read of `source`, when it moves; one with no derivative leaves the call in doubt.
    fn add(&mut self, source: MovedSource, tangent: RealTangent) {
        match tangent {
            RealTangent::Known(slope) if slope != 0.0 => {
                self.moved.insert(source, slope);
            }
            RealTangent::Known(_) => {}
            RealTangent::Missing(cause) => self.doubt = self.doubt.or(Some(cause)),
        }
    }

    /// Whether nothing it reads moves.
    pub(crate) fn is_still(&self) -> bool {
        self.moved.is_empty() && self.doubt.is_none()
    }
}

/// Where the reads of a call take their tangents from, for one param.
pub(crate) struct ReadScope<'s> {
    /// The plan of the nets.
    pub(crate) plan: &'s DigitalPlan,
    /// The nets as the call reads them.
    pub(crate) store: &'s Store,
    /// Where the nets hold reals.
    pub(crate) reals: &'s RealTable,
    /// The derivatives of what the nets hold.
    pub(crate) held: &'s ParamTangents,
    /// The derivatives of the samples of the instant.
    pub(crate) samples: &'s [RealTangent],
    /// That of the time of the instant.
    pub(crate) time: RealTangent,
    /// The tick of the instant.
    pub(crate) at: DigitalTick,
    /// The cause of a change of what the call gives, when it reads a change that has no cause of its own.
    pub(crate) changes: TangentCause,
}

impl ReadScope<'_> {
    /// How the reads `cells` of `instance` move. Refused when it reads a sample the owner gave no tangent of.
    pub(crate) fn of(&self, instance: usize, cells: &[CellReading]) -> Result<CallReads, DigitalError> {
        let mut reads = CallReads::default();
        for (position, cell) in cells.iter().enumerate() {
            let mut read = CallReads::default();
            match cell.source {
                CellSource::Pin { pin, aspect } => self.add_pin(&mut read, instance, self.plan.instances[instance].pins[pin], (aspect, cell))?,
                CellSource::Ambient(Aspect::Time) => read.add(MovedSource::Time, self.time),
                CellSource::Ambient(_) | CellSource::Nothing => {}
            }
            reads.join(position, read);
        }
        Ok(reads)
    }

    /// Adds the read `cell` of the aspect given with it, of a pin bound to `binding`.
    fn add_pin(&self, reads: &mut CallReads, instance: usize, binding: DigitalBinding, (aspect, cell): (PinAspect, &CellReading)) -> Result<(), DigitalError> {
        if let DigitalBinding::Sample(sample) = binding {
            let given = self.samples.get(sample as usize).copied().ok_or_else(|| {
                DigitalError::broken_gradients(format!("the owner gave no tangent of sample {sample}, which `{}` reads", self.plan.instances[instance].path))
            })?;
            reads.add(MovedSource::Sample(sample), given);
        } else if let DigitalBinding::Field { net, offset } = binding {
            // of the param net, the reals of the one param the pin is on
            let size = cell.pin().map_or(0, |pin| self.plan.readings[instance].pins[pin].size);
            self.add_field(reads, net, offset..offset + size, aspect);
        } else if let Some(net) = binding.net() {
            self.add_net(reads, net, self.elements(net, binding, cell), aspect);
        }
        Ok(())
    }

    /// The elements of `net` that `cell` reads through a pin bound to `binding`: element 0 of a net of one carrier.
    fn elements(&self, net: DigitalNetId, binding: DigitalBinding, cell: &CellReading) -> Range<u64> {
        if !self.reals.is_array(net) {
            return 0..1;
        }
        let (first, length) = binding.elements().unwrap_or((0, u64::MAX));
        match cell.is_whole() {
            true => first..first.saturating_add(length),
            false if matches!(binding, DigitalBinding::ArrayElement { .. }) => first..first + 1,
            false => first + cell.element..first + cell.element + 1,
        }
    }

    /// Adds the read of the param whose bytes are `held` in the param net `net`: of that net, what its own reals do.
    fn add_field(&self, reads: &mut CallReads, net: DigitalNetId, held: Range<u32>, aspect: PinAspect) {
        reads.doubt = reads.doubt.or(self.doubt(net, &(0..1), aspect));
        let moving = self.held.now.moving(net, 0..1).filter(|(place, _)| held.contains(&place.leaf));
        for (place, tangent) in moving {
            reads.add(MovedSource::Net { place, previous: false }, tangent);
        }
    }

    /// Adds the read of `aspect` of the elements `elements` of `net`.
    fn add_net(&self, reads: &mut CallReads, net: DigitalNetId, elements: Range<u64>, aspect: PinAspect) {
        let previous = aspect == PinAspect::Previous;
        reads.doubt = reads.doubt.or(self.doubt(net, &elements, aspect));
        if aspect != PinAspect::Changed {
            let held = if previous { &self.held.previous } else { &self.held.now };
            held.moving(net, elements).for_each(|(place, tangent)| reads.add(MovedSource::Net { place, previous }, tangent));
        }
    }

    /// Why what a read of `aspect` of the elements `elements` of `net` gives may be another value. A net that may have been written at
    /// another moment may have changed at another too, and then `prev()` is another value as well.
    fn doubt(&self, net: DigitalNetId, elements: &Range<u64>, aspect: PinAspect) -> Option<TangentCause> {
        // `changed()` of an array net is that of any element
        let every = 0..u64::MAX;
        let elements = if aspect == PinAspect::Changed { &every } else { elements };
        let now = self.held.now.doubt_within(net, elements);
        let mut missed = self.held.missed_within(net, elements).map(|change| (change, change.cause.unwrap_or(self.changes)));
        let doubt = match aspect {
            PinAspect::Value => return now.map(|doubt| doubt.cause),
            PinAspect::Previous => {
                let before = self.held.previous.doubt_within(net, elements).or(now.filter(|doubt| doubt.is_of_the_commit()));
                (before, missed.next())
            }
            PinAspect::Changed => {
                let changes = now.filter(|doubt| doubt.is_of_the_commit() || self.store.changed_at(net, None));
                (changes, missed.find(|(change, _)| change.may_be_at(self.at)))
            }
        };
        doubt.0.map(|doubt| doubt.cause).or(doubt.1.map(|(_, cause)| cause))
    }
}

/// One thing a call gave: a commit of a reaction, or the value a definition gives a net.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CallOutput {
    /// The statement of the commit, or the position of the write.
    pub(crate) statement: u32,
    /// The net it is to; `None` for a pin bound to none.
    pub(crate) net: Option<DigitalNetId>,
    /// The element of an array net.
    pub(crate) element: Option<u64>,
    /// The first byte written.
    pub(crate) offset: u32,
    /// The bytes.
    pub(crate) bytes: Vec<u8>,
    /// The delay of the commit, seconds; 0 of a definition.
    pub(crate) after: f64,
}

impl CallOutput {
    /// The commit `planned`.
    pub(crate) fn of_commit(planned: &Planned) -> CallOutput {
        CallOutput { statement: planned.statement, net: planned.net, element: planned.element, offset: planned.offset, bytes: planned.bytes.to_vec(), after: planned.after }
    }

    /// The reals of it that may have a derivative, by their byte in the value or in the element.
    fn carried(&self, reals: &RealTable) -> Vec<u32> {
        let end = self.offset + self.bytes.len() as u32;
        self.net.map_or(Vec::new(), |net| reals.leaves(net).carried(self.offset..end).collect())
    }

    /// The real at byte `leaf` of the value or of the element.
    fn real(&self, leaf: u32) -> f64 {
        RealBytes::at(&self.bytes, leaf - self.offset).unwrap_or(0.0)
    }
}

/// How one thing a call gave moves with one param.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OutputTangent {
    /// The derivative of its delay.
    pub(crate) after: RealTangent,
    /// That of each real of it, one that does not move included, by its byte in the value or in the element.
    pub(crate) leaves: Vec<(u32, RealTangent)>,
    /// Why something it holds that is not a real with a derivative may be another after a move of the param.
    pub(crate) doubt: Option<TangentCause>,
    /// Whether it is there after any small move of the param: when not, `doubt` says why.
    pub(crate) certain: bool,
    /// Whether its delay jumps where the param is: the commit may be due at another time altogether. A delay with a corner, or one that
    /// moves by too little to be told from its rounding, has no derivative either and does not jump.
    pub(crate) jumps_in_time: bool,
}

/// How everything one call gave moves with one param.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CallTangents {
    /// Of each thing it gave, in order.
    pub(crate) outputs: Vec<OutputTangent>,
    /// Why a move of the param may make it give other things than these, more of them included.
    pub(crate) doubt: Option<TangentCause>,
}

/// A call that can be made again with some of its reads moved, leaving no trace.
pub(crate) trait CallPoint {
    /// The value of the real `source`.
    fn value(&self, source: MovedSource) -> f64;

    /// The absolute tolerance the owner holds `source` to; 0 of what no solve finds.
    fn tolerance(&self, source: MovedSource) -> f64;

    /// What the call gives with each real of `moves` moved by the number beside it; `None` when it fails.
    fn outputs(&mut self, moves: &[(MovedSource, f64)]) -> Option<Vec<CallOutput>>;
}

/// What a call gave with its reads moved ahead, and with them moved behind.
type MovedOutputs = (Vec<CallOutput>, Vec<CallOutput>);

/// The derivatives of what one call gave.
pub(crate) struct CallDifference<'c> {
    /// Where the nets hold reals.
    pub(crate) reals: &'c RealTable,
    /// What the call gave with nothing moved.
    pub(crate) base: &'c [CallOutput],
    /// The scale of the param ([`SampleTangents::scales`](super::SampleTangents)).
    pub(crate) scale: f64,
    /// The position of the instance, and the call.
    pub(crate) call: (usize, RoundedCall),
    /// What it gave from a rounded read that moves.
    pub(crate) rounded: &'c [RoundedWrite],
    /// The length of a tick, seconds.
    pub(crate) tick: f64,
}

impl CallDifference<'_> {
    /// The derivatives of everything the call gave when its reads move as `reads` says.
    pub(crate) fn take(&self, reads: &CallReads, point: &mut dyn CallPoint) -> Result<CallTangents, DigitalError> {
        if let Some(cause) = reads.doubt {
            return Ok(self.doubted(cause));
        }
        let mut call = self.along(reads, point)?;
        for rounded in self.rounded {
            self.lose_rounded(rounded, &mut call);
        }
        Ok(call)
    }

    /// Everything the call gave, when any of it may be another thing for `cause`.
    pub(crate) fn doubted(&self, cause: TangentCause) -> CallTangents {
        self.all(RealTangent::Missing(cause), Some(cause))
    }

    /// Everything the call gave, each derivative `tangent`.
    fn all(&self, tangent: RealTangent, doubt: Option<TangentCause>) -> CallTangents {
        let of = |output: &CallOutput| OutputTangent { after: tangent, leaves: output.carried(self.reals).into_iter().map(|leaf| (leaf, tangent)).collect(), doubt, certain: doubt.is_none(), jumps_in_time: false };
        CallTangents { outputs: self.base.iter().map(of).collect(), doubt }
    }

    /// The derivatives the reads that have one give. Nothing the call gives has one when, at every step, it gives another number of
    /// things or things that differ in more than reals.
    fn along(&self, reads: &CallReads, point: &mut dyn CallPoint) -> Result<CallTangents, DigitalError> {
        let motion: Vec<(MovedSource, f64)> = reads.moved.iter().map(|(source, slope)| (*source, *slope)).collect();
        if motion.is_empty() {
            return Ok(self.all(RealTangent::Known(0.0), None));
        }
        if !(self.scale.is_finite() && self.scale > 0.0) {
            return Err(DigitalError::broken_gradients(format!("the owner gave {} as the scale of a param, which is no step", self.scale)));
        }
        let first = CentralDifference::RELATIVE_STEP * self.scale;
        let steps = RefCell::new(CallSteps { difference: self, motion, point, given: BTreeMap::new() });
        let mut step = first;
        for _ in 0..=CentralDifference::SHORTER {
            let ends = steps.borrow_mut().ends(step);
            if let Some(ends) = ends {
                if !self.keeps_beside_still(&steps, first) {
                    break;
                }
                return Ok(self.slopes(&steps, first, &ends));
            }
            step /= CentralDifference::SHRINK;
        }
        Ok(self.doubted(self.changes()))
    }

    /// Whether the call gives the same, but for its reals, when the reads the param leaves still move by a step of their own size: one that
    /// stands on the level of an `if` does not. `first` is the first step of the param, over which it gives the same.
    fn keeps_beside_still(&self, steps: &RefCell<CallSteps<'_, '_>>, first: f64) -> bool {
        let difference = CentralDifference { step: first, middle: 0.0 };
        let mut steps = steps.borrow_mut();
        let mut kept = KeptCall { steps: &mut steps };
        if !difference.leaves_still(&kept.reads()) {
            return true;
        }
        let Ok(slope) = difference.slope(&mut kept);
        slope.is_some()
    }

    /// The derivative of everything the call gave, from the calls of `steps`, the first of them at the step `first`; `ends` is what it
    /// gave at the first step that left alike what is not real.
    fn slopes(&self, steps: &RefCell<CallSteps<'_, '_>>, first: f64, ends: &MovedOutputs) -> CallTangents {
        let of = |(position, base): (usize, &CallOutput)| {
            let after = self.slope(steps, first, position, &|output| output.after);
            self.moving_output(steps, first, (position, base, after), ends)
        };
        CallTangents { outputs: self.base.iter().enumerate().map(of).collect(), doubt: None }
    }

    /// How `base`, what the call gave at `position`, moves, its delay by `after`. See [`slopes`](Self::slopes).
    fn moving_output(&self, steps: &RefCell<CallSteps<'_, '_>>, first: f64, (position, base, after): (usize, &CallOutput, RealTangent), ends: &MovedOutputs) -> OutputTangent {
        OutputTangent {
            after,
            jumps_in_time: matches!(after, RealTangent::Missing(_)) && self.delay_jumps(steps, first, position),
            leaves: base.carried(self.reals).into_iter().map(|leaf| (leaf, self.slope(steps, first, position, &|output| output.real(leaf)))).collect(),
            doubt: self.in_variant(position, ends),
            certain: true,
        }
    }

    /// Whether the delay of what the call gave at `position` jumps where the param is. A jump keeps its height at the two shortest steps,
    /// `first` being the first; what a corner or a slope moves falls by 8 between them. One of less than a tick is no other time, and
    /// neither is what the rounding of the reads makes of a delay, which is far less.
    fn delay_jumps(&self, steps: &RefCell<CallSteps<'_, '_>>, first: f64, position: usize) -> bool {
        let middle = self.base[position].after;
        let moved = |step: f64| {
            let far = |outputs: &[CallOutput]| (outputs[position].after - middle).abs();
            steps.borrow_mut().ends(step).map_or(f64::INFINITY, |(ahead, behind)| far(&ahead).max(far(&behind)))
        };
        let shortest = first / CentralDifference::SHRINK.powi(CentralDifference::SHORTER);
        let (wide, narrow) = (moved(shortest * CentralDifference::SHRINK), moved(shortest));
        // halfway, by ratio, between the 1 of a jump and the 8 of a corner
        let falls = narrow * CentralDifference::SHRINK.sqrt() <= wide;
        let least = self.tick.max(DifferenceRounding::UNITS * f64::EPSILON * middle.abs());
        narrow > least && !(falls && wide.is_finite())
    }

    /// The derivative of the real `of` of what the call gave at `position`.
    fn slope(&self, steps: &RefCell<CallSteps<'_, '_>>, first: f64, position: usize, of: &dyn Fn(&CallOutput) -> f64) -> RealTangent {
        let middle = of(&self.base[position]);
        if !middle.is_finite() {
            // a delay that never ends, for one: it does not move, or it has no slope
            let (ahead, behind) = steps.borrow_mut().ends(first).map_or((f64::NAN, f64::NAN), |(ahead, behind)| (of(&ahead[position]), of(&behind[position])));
            let still = ahead.to_bits() == middle.to_bits() && behind.to_bits() == middle.to_bits();
            return if still { RealTangent::Known(0.0) } else { RealTangent::Missing(self.no_slope()) };
        }
        let Ok(slope) = CentralDifference { step: first, middle }.slope(&mut GivenReal { steps: &mut steps.borrow_mut(), position, of });
        slope.map_or(RealTangent::Missing(self.no_slope()), RealTangent::Known)
    }

    /// Whether `outputs` are what the call gave but for its reals, and but for what it rounded.
    fn is_alike(&self, outputs: &[CallOutput]) -> bool {
        let place = |output: &CallOutput| (output.statement, output.net, output.element, output.offset, output.bytes.len());
        let alike = |(base, output): (&CallOutput, &CallOutput)| {
            let same_delay = self.is_rounded(base, true) || base.after.is_infinite() == output.after.is_infinite();
            let same_bytes = self.is_rounded(base, false) || base.net.is_none_or(|net| self.reals.leaves(net).same_but_reals(base.offset, &base.bytes, &output.bytes));
            place(base) == place(output) && same_delay && same_bytes
        };
        outputs.len() == self.base.len() && self.base.iter().zip(outputs).all(alike)
    }

    /// Whether `output`, its delay when `delay` says so and else its bytes, comes of a rounded read that moves.
    fn is_rounded(&self, output: &CallOutput, delay: bool) -> bool {
        self.rounded.iter().any(|rounded| rounded.write == output.statement && rounded.delay == delay)
    }

    /// Why the net of what the call gave at `position` is in doubt when a real in a variant of an `enum` differs in `ends`: no layout
    /// says when it is there, so no derivative names it.
    fn in_variant(&self, position: usize, (ahead, behind): &MovedOutputs) -> Option<TangentCause> {
        let base = &self.base[position];
        let net = base.net.filter(|_| !self.is_rounded(base, false))?;
        let differs = |moved: &[CallOutput]| self.reals.leaves(net).variant_differs(base.offset, &base.bytes, &moved[position].bytes);
        (differs(ahead) || differs(behind)).then_some(TangentCause::InVariant { net: net.0 })
    }

    /// Takes from `call` the derivative of what `rounded` names: a delay, or the reals written and the whole net when it holds anything
    /// else.
    fn lose_rounded(&self, rounded: &RoundedWrite, call: &mut CallTangents) {
        let written = call.outputs.iter_mut().zip(self.base).filter(|(_, base)| base.statement == rounded.write);
        for (output, base) in written {
            if rounded.delay {
                output.after = RealTangent::Missing(rounded.cause);
                output.jumps_in_time = false;
                continue;
            }
            output.leaves.iter_mut().for_each(|(_, tangent)| *tangent = RealTangent::Missing(rounded.cause));
            if base.net.is_some_and(|net| self.reals.leaves(net).is_discrete()) {
                output.doubt = output.doubt.or(Some(rounded.cause));
            }
        }
    }

    /// The cause of a call that gives another number of things, or things that differ in more than reals.
    fn changes(&self) -> TangentCause {
        CallDifference::changes_of(self.call)
    }

    /// The cause of a change of what `call`, the position of an instance and its call, gives.
    pub(crate) fn changes_of(call: (usize, RoundedCall)) -> TangentCause {
        let instance = call.0 as u32;
        match call.1 {
            RoundedCall::Function(function) => TangentCause::OutputChanges { instance, function },
            RoundedCall::Reaction(reaction) => TangentCause::CommitsChange { instance, reaction },
        }
    }

    /// The cause of a real that jumps, turns a corner, or is steeper than a step tells.
    fn no_slope(&self) -> TangentCause {
        TangentCause::NoSlope { instance: self.call.0 as u32, call: self.call.1 }
    }
}

/// The calls of one difference, by what each moved: each is made once, whatever the reals it gives.
struct CallSteps<'s, 'p> {
    /// The difference.
    difference: &'s CallDifference<'s>,
    /// The reals that move, and their derivatives.
    motion: Vec<(MovedSource, f64)>,
    /// The call.
    point: &'s mut (dyn CallPoint + 'p),
    /// What the call gave, by the reals moved, each by its position in `motion` and the bits of its change; `None` when it failed or was not
    /// the same but for its reals.
    given: BTreeMap<Vec<(usize, u64)>, Option<Vec<CallOutput>>>,
}

impl CallSteps<'_, '_> {
    /// The reals that move.
    fn reads(&self) -> Vec<MovedRead> {
        let read = |(source, motion): &(MovedSource, f64)| MovedRead { value: self.point.value(*source), motion: *motion, tolerance: self.point.tolerance(*source) };
        self.motion.iter().map(read).collect()
    }

    /// What the call gives with each real of `moves` moved by the number beside it.
    fn moved(&mut self, moves: &[(usize, f64)]) -> Option<&Vec<CallOutput>> {
        let CallSteps { difference, motion, point, given } = self;
        let made = || {
            let moves: Vec<(MovedSource, f64)> = moves.iter().map(|(position, change)| (motion[*position].0, *change)).collect();
            point.outputs(&moves).filter(|given| difference.is_alike(given))
        };
        given.entry(moves.iter().map(|(position, change)| (*position, change.to_bits())).collect()).or_insert_with(made).as_ref()
    }

    /// What the call gives with every real moved `step` ahead and `step` behind; `None` when either is not the same but for its reals.
    fn ends(&mut self, step: f64) -> Option<MovedOutputs> {
        let moves = |step: f64| self.motion.iter().enumerate().map(|(position, (_, tangent))| (position, tangent * step)).collect::<Vec<_>>();
        let (ahead, behind) = (moves(step), moves(-step));
        let ahead = self.moved(&ahead)?.clone();
        Some((ahead, self.moved(&behind)?.clone()))
    }
}

/// Whether a call gives the same but for its reals, as a function of what it reads: 0 where it does, and no number where it does not.
struct KeptCall<'g, 's, 'p> {
    /// The calls.
    steps: &'g mut CallSteps<'s, 'p>,
}

impl MovedFunction for KeptCall<'_, '_, '_> {
    type Error = Infallible;

    fn reads(&self) -> Vec<MovedRead> {
        self.steps.reads()
    }

    fn moved(&mut self, moves: &[(usize, f64)]) -> Result<f64, Infallible> {
        Ok(self.steps.moved(moves).map_or(f64::NAN, |_| 0.0))
    }
}

/// One real of what a call gave at a position, as a function of what the call reads.
struct GivenReal<'g, 's, 'p> {
    /// The calls.
    steps: &'g mut CallSteps<'s, 'p>,
    /// The position.
    position: usize,
    /// The real.
    of: &'g dyn Fn(&CallOutput) -> f64,
}

impl MovedFunction for GivenReal<'_, '_, '_> {
    type Error = Infallible;

    fn reads(&self) -> Vec<MovedRead> {
        self.steps.reads()
    }

    fn moved(&mut self, moves: &[(usize, f64)]) -> Result<f64, Infallible> {
        Ok(self.steps.moved(moves).map_or(f64::NAN, |given| (self.of)(&given[self.position])))
    }
}
