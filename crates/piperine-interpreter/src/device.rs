//! The generic device: one `BodyFactory` per body, leaked once and turned into a `RawDeviceType` by
//! `RawDeviceType::made_by`; each instance it creates (`Interpreted`) runs the body's functions through the lens of
//! the authoring surface by walking its `analog` block.

use std::sync::Arc;

use piperine_abi::device::{DeviceFactory, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::shape::builder::SharedShape;
use piperine_abi::shape::index::{FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_ir::{Body, BodyId, BranchKind, Ir, ValueType};

use crate::dual::InterpreterDual;
use piperine_plan::{BodyPlan, FunctionPlan, PlanMode, PlanSource, PlanTarget, PlanTerm};
use crate::walk::{WalkFrame, WalkHeld, Sums, WalkValue, InterpreterWalk};

/// The factory of one body: the design, the body, its plan.
#[derive(Debug)]
pub struct BodyFactory {
    pub(crate) ir: Arc<Ir>,
    pub(crate) body: BodyId,
    pub(crate) plan: Arc<BodyPlan>,
}

/// One instance of a body. It holds no state between calls (ABI §8.4).
#[derive(Debug)]
pub struct Interpreted {
    pub(crate) ir: Arc<Ir>,
    pub(crate) body: BodyId,
    pub(crate) plan: Arc<BodyPlan>,
}

impl Interpreted {
    /// The fault code of a function the interpreter does not run.
    pub const UNRUN: u32 = 2;

    /// The plan of the instance's body.
    pub fn plan(&self) -> &BodyPlan {
        &self.plan
    }

    /// The IR body interpreted by this instance.
    fn body(&self) -> Body<'_> {
        self.ir.body(self.body)
    }

    /// The frame and params of function `f` from the call's reads: each differentiable read
    /// seeded in its slot, every other read a plain value; a cell `f` does not read is `None`
    /// and a param it does not read `WalkValue::Unread` (see `walk`). With `pins_at_zero`, every continuous pin reads 0 (its
    /// tangent kept): the walk of the affine rule.
    fn inputs(&self, f: &FunctionPlan, cx: &FunctionFrameLens<'_>, pins_at_zero: bool) -> Result<(WalkFrame, Vec<WalkValue>), Fault> {
        let body = self.body();
        let mut frame = WalkFrame {
            nodes: vec![None; body.nodes().len()],
            flows: vec![None; body.branches().len()],
            limits: vec![None; body.limits().len()],
            stimuli: vec![None; body.stimuli().len()],
            ..WalkFrame::default()
        };
        let mut params: Vec<WalkValue> = body
            .params()
            .iter()
            .map(|_| WalkValue::Unread)
            .collect();
        for (i, source) in f.reads.iter().enumerate() {
            if matches!(source, PlanSource::LimitLast(_) | PlanSource::LimitAge(_) | PlanSource::Static) {
                continue; // the site's own reads (`Held`), not values of the block
            }
            let read = || -> Result<InterpreterDual, Fault> {
                let v = if pins_at_zero && source.is_pin() { 0.0 } else { Self::real(cx, i)? };
                Ok(if i < f.slots { InterpreterDual::seeded(v, i, f.slots) } else { InterpreterDual::constant(v) })
            };
            let cell = match *source {
                PlanSource::Node(n) => frame.nodes.get_mut(n as usize),
                PlanSource::BranchFlow(b) => frame.flows.get_mut(b as usize),
                PlanSource::LimitValue(k) => frame.limits.get_mut(k as usize),
                PlanSource::StimulusValue(k) => frame.stimuli.get_mut(k as usize),
                PlanSource::Temperature => Some(&mut frame.temperature),
                PlanSource::Gmin => Some(&mut frame.gmin),
                PlanSource::SourceScale => Some(&mut frame.source_scale),
                PlanSource::Param(p) => {
                    if let Some(slot) = params.get_mut(p as usize) {
                        let bool_param = body.params().get(p as usize).is_some_and(|x| x.value_type == ValueType::Bool);
                        *slot = if bool_param { WalkValue::Bool(Self::flag(cx, i)?) } else { WalkValue::Real(read()?) };
                    }
                    None
                }
                PlanSource::LimitLast(_) | PlanSource::LimitAge(_) | PlanSource::Static => None,
                // `now()`: `Interpreter::new` refuses every body that reads it (msl-digital T22).
                PlanSource::Time => None,
                // `freq()` and `analysis(..)`: not a frame cell; the walk refuses the read by name.
                PlanSource::Frequency | PlanSource::Analysis(_) | PlanSource::Fired(_) => None,
                // whether the run set its temperature: a flag of the frame, read as a bool
                PlanSource::TemperatureGiven => {
                    frame.temperature_given = Some(Self::flag(cx, i)?);
                    None
                }
                // the tick length of a reaction: no body with a reaction runs here (R1)
                // the settle pin of a `settle` event: refused by name (§13 rule 17)
                PlanSource::Settle => None,
                // A carrier read: `Interpreter::new` refuses every body with a carrier (R1).
                PlanSource::Carrier(_) | PlanSource::Others(_) | PlanSource::CarrierChanged(_) | PlanSource::Delayed(_) | PlanSource::DelayedChanged(_) | PlanSource::Crossed(_) => None,
                // a timer's pin, a previous value: `Interpreter::new` refuses every body with an
                // `at` or a carrier (msl-digital T22).
                PlanSource::Timer(_) | PlanSource::CarrierPrevious(_) => None,
                // an array carrier, whole or one element: refused by name in the same way (composite-values R1)
                PlanSource::Whole(..) | PlanSource::Element(..) => None,
                // a derivative site's rate: no body that has one reaches the interpreter, which
                // refuses it by name (analog-structure R1, AS-17).
                PlanSource::Derivative(_) => None,
                // a delay site's output: no body that has one reaches the interpreter, which
                // refuses it by name (analog-operators R1, AO-11)
                PlanSource::Delay(_) => None,
                // a convolution site's output or its kernel's lag: refused by name likewise (compiled only, per MD-92
                // of interpreter-removal)
                PlanSource::Convolution(_) | PlanSource::KernelLag(_) => None,
                // a noise source's input: refused by name likewise (AO-11)
                PlanSource::NoiseValue(_) => None,
                // a session parameter: refused by name likewise (AO-11)
                PlanSource::SessionParameter(_) => None,
                // a param's previous value or changed byte: refused by name likewise (T15)
                PlanSource::ParamPrevious(_) | PlanSource::ParamChanged(_) => None,
            };
            if let Some(cell) = cell {
                *cell = Some(read()?);
            }
        }
        Ok((frame, params))
    }

    /// The real the read at `i` holds.
    fn real(cx: &FunctionFrameLens<'_>, i: usize) -> Result<f64, Fault> {
        cx.read::<f64>(ReadPosition::at(i as u32))
    }

    /// The `BOOL` the read at `i` holds: any byte but 0 is true.
    fn flag(cx: &FunctionFrameLens<'_>, i: usize) -> Result<bool, Fault> {
        Ok(cx.read::<u8>(ReadPosition::at(i as u32))? != 0)
    }

    /// Writes `value` to the write at `w`.
    fn put(cx: &mut FunctionFrameLens<'_>, w: usize, value: f64) -> Result<(), Fault> {
        cx.write(WritePosition::at(w as u32), &value)
    }

    /// The value of term `t` after a `Terms` walk.
    fn term(&self, t: PlanTerm, sums: &Sums, frame: &WalkFrame) -> Result<InterpreterDual, Fault> {
        let body = self.body();
        let sum = |list: &[Option<InterpreterDual>], b: u32| list.get(b as usize).cloned().flatten();
        let missing = |what: &str, b: u32| {
            Fault::new(InterpreterWalk::UNEXECUTED, format!("{}: branch {b} has no {what} sum after the walk", body.name()))
        };
        let unread = |what: &str, b: u32| {
            Fault::new(InterpreterWalk::UNDECLARED, format!("{}: branch {b}'s {what} is not a read of its function", body.name()))
        };
        Ok(match t {
            PlanTerm::Flow(b) => sum(&sums.direct, b).ok_or_else(|| missing("direct", b))?,
            PlanTerm::Charge(b) => {
                let q = sum(&sums.ddt, b).ok_or_else(|| missing("ddt", b))?;
                let potential = body.branches().get(b as usize).is_some_and(|x| x.kind == BranchKind::Potential);
                if potential { -q } else { q }
            }
            PlanTerm::Current(b) => frame.flow(b).ok_or_else(|| unread("flow pin", b))?,
            // the interpreter refuses a body with a derivative site by name (R1, AS-17)
            PlanTerm::DerivativeRate(k) | PlanTerm::DerivativeState(k) => {
                return Err(Fault::new(InterpreterWalk::UNEXECUTED, format!("{}: derivative site {k} is not run by the interpreter", body.name())));
            }
            // the interpreter refuses a body with a delay site by name (R1, AO-11)
            PlanTerm::DelayOutput(k) | PlanTerm::DelayHistory(k) => {
                return Err(Fault::new(InterpreterWalk::UNEXECUTED, format!("{}: delay site {k} is not run by the interpreter", body.name())));
            }
            // and a body with a convolution site (compiled only, per MD-92 of interpreter-removal)
            PlanTerm::ConvolutionOutput(k) | PlanTerm::ConvolutionHistory(k) => {
                return Err(Fault::new(InterpreterWalk::UNEXECUTED, format!("{}: convolution site {k} is not run by the interpreter", body.name())));
            }
            PlanTerm::Eq(b) => {
                let branch = &body.branches()[b as usize];
                let v = frame.probe(branch.plus, branch.minus).ok_or_else(|| unread("probe", b))?;
                match sum(&sums.direct, b) {
                    Some(s) => v - s,
                    None => v,
                }
            }
        })
    }

    /// The `terms` function. A term the plan marks affine is written as `c + Σ g_j·x_j`:
    /// `c` and the pin partials `g` from a walk with every continuous pin read as 0, the sum
    /// folded from `0.0` over its pin partials in declared order, as the assembly folds the
    /// right side (`piperine-analog-solver`'s `Linear::dot`), so a linear row leaves no
    /// round-off there. Every other value and partial comes from the walk at the iterate.
    fn terms(&self, f: &FunctionPlan, cx: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let pin = |slot: usize| f.reads.get(slot).is_some_and(|r| r.is_pin());
        let affine = |w: usize| f.affine.get(w).copied().unwrap_or(false);
        let at_iterate = (0..f.writes.len()).any(|w| !affine(w))
            || f.partials.iter().any(|(w, slot)| affine(*w) && !pin(*slot));
        let iterate = if at_iterate { Some(self.walk_terms(f, cx, false)?) } else { None };
        let zero = if f.affine.iter().any(|a| *a) { Some(self.walk_terms(f, cx, true)?) } else { None };
        let pick = |w: usize, slot: Option<usize>| -> Result<&InterpreterDual, Fault> {
            let from_zero = affine(w) && slot.is_none_or(pin);
            let walk = if from_zero { zero.as_ref() } else { iterate.as_ref() };
            walk.and_then(|values| values.get(w))
                .ok_or_else(|| Fault::new(InterpreterWalk::UNEXECUTED, format!("write {w} has no walk to read from")))
        };
        for w in 0..f.writes.len() {
            let value = pick(w, None)?;
            let v = if affine(w) {
                let fold = f
                    .partials
                    .iter()
                    .filter(|(pw, slot)| *pw == w && pin(*slot))
                    .try_fold(0.0, |s, (_, slot)| Ok::<f64, Fault>(s + value.tangent(*slot) * Self::real(cx, *slot)?))?;
                value.value + fold
            } else {
                value.value
            };
            Self::put(cx, w, v)?;
        }
        for (p, (w, slot)) in f.partials.iter().enumerate() {
            if cx.wanted(p) {
                let g = pick(*w, Some(*slot))?.tangent(*slot);
                cx.partial(p, g)?;
            }
        }
        Ok(())
    }

    /// The function of `limit` site `k`: `PROPOSED` with its partials and `LIMITED`. Nothing is
    /// written when the walk faults.
    fn limit(&self, f: &FunctionPlan, k: u32, cx: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let name = self.body().name();
        let at = |s: PlanSource| f.reads.iter().position(|r| *r == s);
        let (Some(last), Some(age), Some(is_static)) = (at(PlanSource::LimitLast(k)), at(PlanSource::LimitAge(k)), at(PlanSource::Static))
        else {
            return Err(Fault::new(InterpreterWalk::UNEXECUTED, format!("{name}: limit {k} does not read LAST, AGE and STATIC")));
        };
        let held = WalkHeld { last: Self::real(cx, last)?, age: cx.read::<u8>(ReadPosition::at(age as u32))?, is_static: Self::flag(cx, is_static)? };
        let (frame, params) = self.inputs(f, cx, false)?;
        let mut walk = InterpreterWalk::analog(self.body(), PlanMode::Limit(k), frame, params);
        walk.hold(held);
        walk.run()?;
        let Some(result) = walk.limited().cloned() else {
            return Err(Fault::new(InterpreterWalk::UNEXECUTED, format!("{name}: limit {k} wrote nothing")));
        };
        for (j, w) in f.writes.iter().enumerate() {
            match *w {
                PlanTarget::Proposed(_) => Self::put(cx, j, result.proposed.value)?,
                PlanTarget::Limited(_) => Self::put(cx, j, result.limited)?,
                other => return Err(Fault::new(InterpreterWalk::UNEXECUTED, format!("{name}: limit {k} writes {other:?}"))),
            }
        }
        for (p, (_, slot)) in f.partials.iter().enumerate() {
            if cx.wanted(p) {
                cx.partial(p, result.proposed.tangent(*slot))?;
            }
        }
        Ok(())
    }

    /// The function of `ac_stim` site `k`: its strength, `RE` then `IM`, one write.
    fn stimulus(&self, f: &FunctionPlan, k: u32, cx: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let name = self.body().name();
        let (frame, params) = self.inputs(f, cx, false)?;
        let mut walk = InterpreterWalk::analog(self.body(), PlanMode::Stimulus(k), frame, params);
        walk.run()?;
        let Some((re, im)) = walk.phasor() else {
            return Err(Fault::new(InterpreterWalk::UNEXECUTED, format!("{name}: stim {k} wrote nothing")));
        };
        match f.writes.as_slice() {
            [PlanTarget::StimulusReal(_), PlanTarget::StimulusImaginary(_)] => cx.write(WritePosition::at(0), &[re, im]),
            other => Err(Fault::new(InterpreterWalk::UNEXECUTED, format!("{name}: stim {k} writes {other:?}"))),
        }
    }

    /// The `where` of param `p`: the condition over the params it reads, written as a `BIT`.
    fn check(&self, f: &FunctionPlan, p: u32, cx: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let body = self.body();
        let Some(condition) = body.params().get(p as usize).and_then(|x| x.check) else {
            return Err(Fault::new(InterpreterWalk::UNEXECUTED, format!("{}: param {p} has no `where`", body.name())));
        };
        let (_, params) = self.inputs(f, cx, false)?;
        let ok = InterpreterWalk::new(self.ir.as_ref(), params, body.locals().len()).eval_bool(condition)?;
        cx.write(WritePosition::at(0), if ok { &HIGH } else { &LOW })?;
        Ok(())
    }

    /// One `Terms` walk: the value of each write of `f`, in order.
    fn walk_terms(&self, f: &FunctionPlan, cx: &FunctionFrameLens<'_>, pins_at_zero: bool) -> Result<Vec<InterpreterDual>, Fault> {
        let (frame, params) = self.inputs(f, cx, pins_at_zero)?;
        let mut walk = InterpreterWalk::analog(self.body(), PlanMode::Terms, frame, params);
        walk.run()?;
        let Some((sums, frame)) = walk.finish() else {
            return Err(Fault::new(InterpreterWalk::UNEXECUTED, "the walk lost its frame"));
        };
        let mut values = Vec::with_capacity(f.writes.len());
        for w in &f.writes {
            let PlanTarget::Term(t) = *w else {
                return Err(Fault::new(InterpreterWalk::UNEXECUTED, format!("{}: the terms function writes {w:?}", self.body().name())));
            };
            values.push(self.term(t, &sums, &frame)?);
        }
        Ok(values)
    }
}

impl DeviceFactory for BodyFactory {
    type Instance = Interpreted;

    fn default_shape(&self) -> &SharedShape {
        self.plan.shared_shape()
    }

    /// Every instance of a body gets the plan's shape: no M1 param is structural (ABI
    /// Annex A). The values seed the param nets; the solver, not the shape, holds them (ABI §5.2).
    fn create(&self, _values: &ParameterValues<'_>) -> Result<(Interpreted, SharedShape), Fault> {
        let instance = Interpreted { ir: Arc::clone(&self.ir), body: self.body, plan: Arc::clone(&self.plan) };
        Ok((instance, self.plan.shared_shape().clone()))
    }

    fn evaluate(instance: &Interpreted, function: FunctionIndex, cx: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let name = instance.body().name();
        let k = function.position();
        let Some(f) = instance.plan.functions().get(k as usize) else {
            return Err(Fault::new(Interpreted::UNRUN, format!("{name}: function {k} does not exist")));
        };
        match f.mode {
            PlanMode::Terms => instance.terms(f, cx),
            PlanMode::Limit(site) => instance.limit(f, site, cx),
            PlanMode::Stimulus(site) => instance.stimulus(f, site, cx),
            PlanMode::Check(param) => instance.check(f, param, cx),
            // `Interpreter::new` refuses every body with a carrier, so no digital function runs (R1).
            PlanMode::Cross(_) | PlanMode::Drive(_) | PlanMode::Event(_) | PlanMode::DelayedEvent(_) | PlanMode::Rearm { .. } => {
                Err(Fault::new(Interpreted::UNRUN, format!("{name}: function {k} is digital; the interpreter runs none")))
            }
            // `bound_step` and a `cross` tolerance: refused by name (T12).
            PlanMode::Cap(_)
            | PlanMode::Ttol(_)
            | PlanMode::Etol(_)
            | PlanMode::DerivativeAbstol(_)
            | PlanMode::DelayMaximum(_)
            | PlanMode::Noise(_)
            | PlanMode::ConvolutionKernel(_)
            | PlanMode::ConvolutionSteady(_)
            | PlanMode::ConvolutionResponse(_)
            | PlanMode::ConvolutionTolerances(_) => {
                Err(Fault::new(Interpreted::UNRUN, format!("{name}: function {k} is digital; the interpreter runs none")))
            }
        }
    }

    /// No M1 body has a reaction (the digital side is M2).
    fn react(instance: &Interpreted, reaction: ReactionIndex, _cx: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let name = instance.ir.body(instance.body).name();
        Err(Fault::new(Interpreted::UNRUN, format!("{name}: reaction {} does not exist", reaction.position())))
    }
}
