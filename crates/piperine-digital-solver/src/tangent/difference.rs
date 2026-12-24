//! The difference of one call of a device, a reaction or a definition: it is called again with its real reads moved forth and back
//! along their tangents, and half the difference of what it gives over the step is the derivative of that. What a call gives must
//! be the same but for its reals; where it is not, nothing it gives has a derivative.
//!
//! A read with no derivative takes the derivative from what it moves and from nothing else: it is moved alone, by a step of its
//! own size, and what stays the same keeps the derivative the other reads give it.

use std::collections::BTreeMap;
use std::ops::Range;

use piperine_abi::shape::specification::Aspect;

use crate::error::DigitalError;
use crate::net::DigitalNetId;
use crate::plan::{DigitalBinding, DigitalPlan};
use crate::reading::{CellReading, CellSource, PinAspect};
use crate::run::Planned;
use crate::store::Store;

use super::held::ParamTangents;
use super::leaves::{RealBytes, RealPlace, RealTable};
use super::reaction::ReactionDifference;
use super::{Tangent, TangentCause};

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
    /// The reals that move, each once.
    moved: BTreeMap<MovedSource, Tangent>,
    /// Why something else it reads may be another value after any move of the param: a value that is not real, or a change.
    doubt: Option<TangentCause>,
}

impl CallReads {
    /// Adds a read of `source`, when it moves.
    fn add(&mut self, source: MovedSource, tangent: Tangent) {
        if !tangent.is_zero() {
            self.moved.insert(source, tangent);
        }
    }

    /// Whether nothing it reads moves.
    pub(crate) fn is_still(&self) -> bool {
        self.moved.is_empty() && self.doubt.is_none()
    }

    /// The reals with a derivative, and how far each moves when the param moves by `change`.
    fn along(&self, change: f64) -> Vec<(MovedSource, f64)> {
        let known = |(source, tangent): (&MovedSource, &Tangent)| match tangent {
            Tangent::Known(tangent) => Some((*source, tangent * change)),
            Tangent::Missing(_) => None,
        };
        self.moved.iter().filter_map(known).collect()
    }

    /// The reals with none, and why.
    fn missing(&self) -> impl Iterator<Item = (MovedSource, TangentCause)> + '_ {
        self.moved.iter().filter_map(|(source, tangent)| match tangent {
            Tangent::Missing(cause) => Some((*source, *cause)),
            Tangent::Known(_) => None,
        })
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
    pub(crate) samples: &'s [Tangent],
    /// That of the time of the instant.
    pub(crate) time: Tangent,
}

impl ReadScope<'_> {
    /// How the reads `cells` of `instance` move. Refused when it reads a sample the owner gave no tangent of.
    pub(crate) fn of(&self, instance: usize, cells: &[CellReading]) -> Result<CallReads, DigitalError> {
        let mut reads = CallReads::default();
        for cell in cells {
            match cell.source {
                CellSource::Pin { pin, aspect } => self.add_pin(&mut reads, instance, self.plan.instances[instance].pins[pin], (aspect, cell))?,
                CellSource::Ambient(Aspect::Time) => reads.add(MovedSource::Time, self.time),
                CellSource::Ambient(_) | CellSource::Nothing => {}
            }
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

    /// Adds the read of `aspect` of the elements `elements` of `net`.
    fn add_net(&self, reads: &mut CallReads, net: DigitalNetId, elements: Range<u64>, aspect: PinAspect) {
        let previous = aspect == PinAspect::Previous;
        let held = if previous { &self.held.previous } else { &self.held.now };
        let array = self.reals.is_array(net);
        let cause = if array { held.cause_within(net, &elements) } else { held.cause(net, None) };
        if aspect == PinAspect::Changed {
            reads.doubt = reads.doubt.or(cause.filter(|_| self.store.changed_at(net, None)));
            return;
        }
        match cause {
            Some(cause) if array || self.reals.leaves(net).is_discrete() => reads.doubt = Some(cause),
            Some(cause) => {
                for leaf in self.reals.leaves(net).carried(0..u32::MAX) {
                    reads.add(MovedSource::Net { place: RealPlace { net, element: 0, leaf }, previous }, Tangent::Missing(cause));
                }
            }
            None => held.moving(net, elements).for_each(|(place, tangent)| reads.add(MovedSource::Net { place, previous }, tangent)),
        }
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

    /// Whether `other` differs from it in reals alone, `reals` saying where they are.
    fn matches(&self, other: &CallOutput, reals: &RealTable) -> bool {
        let same_place = (self.statement, self.net, self.element, self.offset) == (other.statement, other.net, other.element, other.offset);
        let same_bytes = || self.net.is_none_or(|net| reals.leaves(net).same_but_reals(self.offset, &self.bytes, &other.bytes));
        same_place && self.after.is_infinite() == other.after.is_infinite() && same_bytes()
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
    pub(crate) after: Tangent,
    /// That of each real of it, one that does not move included, by its byte in the value or in the element.
    pub(crate) leaves: Vec<(u32, Tangent)>,
    /// Why a move of the param may leave no such thing, or another one in its place.
    pub(crate) doubt: Option<TangentCause>,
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

    /// What the call gives with each real of `moves` moved by the number beside it; `None` when it fails.
    fn outputs(&mut self, moves: &[(MovedSource, f64)]) -> Option<Vec<CallOutput>>;

    /// The name of `net`.
    fn net_name(&self, net: DigitalNetId) -> String;
}

/// The derivatives of what one call gave.
pub(crate) struct CallDifference<'c> {
    /// Where the nets hold reals.
    pub(crate) reals: &'c RealTable,
    /// What the call gave with nothing moved.
    pub(crate) base: &'c [CallOutput],
    /// The scale of the param ([`SampleTangents::scales`](super::SampleTangents)).
    pub(crate) scale: f64,
    /// Why nothing has a derivative when what the call gives changes.
    pub(crate) cause: TangentCause,
}

/// What a call gave with its reads moved forth, and with them moved back.
type MovedOutputs = (Vec<CallOutput>, Vec<CallOutput>);

impl CallDifference<'_> {
    /// The derivatives of everything the call gave when its reads move as `reads` says.
    pub(crate) fn take(&self, reads: &CallReads, point: &mut dyn CallPoint) -> Result<CallTangents, DigitalError> {
        if let Some(cause) = reads.doubt {
            return Ok(self.doubted(cause));
        }
        let mut call = self.along(reads, point)?;
        for (source, cause) in reads.missing() {
            self.probe((source, cause), point, &mut call)?;
        }
        Ok(call)
    }

    /// Everything the call gave, when any of it may be another thing for `cause`.
    pub(crate) fn doubted(&self, cause: TangentCause) -> CallTangents {
        self.all(Tangent::Missing(cause), Some(cause))
    }

    /// Everything the call gave, each derivative `tangent`.
    fn all(&self, tangent: Tangent, doubt: Option<TangentCause>) -> CallTangents {
        let of = |output: &CallOutput| OutputTangent { after: tangent, leaves: output.carried(self.reals).into_iter().map(|leaf| (leaf, tangent)).collect(), doubt };
        CallTangents { outputs: self.base.iter().map(of).collect(), doubt }
    }

    /// The derivatives the reads that have one give: by the first step, and by the finer one when the first changes what is given.
    fn along(&self, reads: &CallReads, point: &mut dyn CallPoint) -> Result<CallTangents, DigitalError> {
        if reads.along(1.0).is_empty() {
            return Ok(self.all(Tangent::Known(0.0), None));
        }
        if !(self.scale.is_finite() && self.scale > 0.0) {
            return Err(DigitalError::broken_gradients(format!("the owner gave {} as the scale of a param, which is no step", self.scale)));
        }
        for finer in [false, true] {
            let change = ReactionDifference { finer }.change(self.scale);
            if let Some((forth, back)) = self.both(&reads.along(change), point)? {
                return Ok(self.slopes(&forth, &back, change));
            }
        }
        Ok(self.doubted(self.cause))
    }

    /// What the call gives with its reads moved by `moves` and by their opposites; `None` when either fails or is not the same but for
    /// its reals.
    fn both(&self, moves: &[(MovedSource, f64)], point: &mut dyn CallPoint) -> Result<Option<MovedOutputs>, DigitalError> {
        let opposite: Vec<(MovedSource, f64)> = moves.iter().map(|(source, change)| (*source, -change)).collect();
        let (Some(forth), Some(back)) = (point.outputs(moves), point.outputs(&opposite)) else { return Ok(None) };
        let (forth, back) = (self.matched(forth, point)?, self.matched(back, point)?);
        Ok(forth.zip(back))
    }

    /// `outputs` when they differ from what the call gave in reals alone. A real in a variant of an `enum` that moves is refused
    /// by name: no layout says when it is there.
    fn matched(&self, outputs: Vec<CallOutput>, point: &dyn CallPoint) -> Result<Option<Vec<CallOutput>>, DigitalError> {
        if outputs.len() != self.base.len() || !self.base.iter().zip(&outputs).all(|(base, output)| base.matches(output, self.reals)) {
            return Ok(None);
        }
        for (base, output) in self.base.iter().zip(&outputs) {
            if let Some(net) = base.net.filter(|net| self.reals.leaves(*net).variant_differs(base.offset, &base.bytes, &output.bytes)) {
                return Err(DigitalError::gradients(format!("a real in a variant of an enum that `{}` holds moves with a param, and carries no derivative", point.net_name(net))));
            }
        }
        Ok(Some(outputs))
    }

    /// Half the difference of `forth` and `back` over `change`, for everything the call gave.
    fn slopes(&self, forth: &[CallOutput], back: &[CallOutput], change: f64) -> CallTangents {
        let slope = |forth: f64, back: f64| match (forth - back) / (2.0 * change) {
            _ if forth == back => Tangent::Known(0.0),
            slope if slope.is_finite() => Tangent::Known(slope),
            _ => Tangent::Missing(self.cause),
        };
        let of = |(forth, back): (&CallOutput, &CallOutput)| OutputTangent {
            after: slope(forth.after, back.after),
            leaves: forth.carried(self.reals).into_iter().map(|leaf| (leaf, slope(forth.real(leaf), back.real(leaf)))).collect(),
            doubt: None,
        };
        CallTangents { outputs: forth.iter().zip(back).map(of).collect(), doubt: None }
    }

    /// Takes the derivatives from what `source`, which has none for `cause`, moves.
    fn probe(&self, (source, cause): (MovedSource, TangentCause), point: &mut dyn CallPoint, call: &mut CallTangents) -> Result<(), DigitalError> {
        let size = point.value(source).abs();
        let step = ReactionDifference { finer: false }.change(if size > 0.0 && size.is_finite() { size } else { 1.0 });
        let Some((forth, back)) = self.both(&[(source, step)], point)? else {
            *call = self.doubted(cause);
            return Ok(());
        };
        for ((output, base), (forth, back)) in call.outputs.iter_mut().zip(self.base).zip(forth.iter().zip(&back)) {
            let moves = |of: &dyn Fn(&CallOutput) -> f64| [forth, back].iter().any(|moved| of(moved).to_bits() != of(base).to_bits());
            if moves(&|output| output.after) {
                output.after = Tangent::Missing(cause);
            }
            for (leaf, tangent) in &mut output.leaves {
                if moves(&|output| output.real(*leaf)) {
                    *tangent = Tangent::Missing(cause);
                }
            }
        }
        Ok(())
    }
}
