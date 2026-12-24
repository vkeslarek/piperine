//! How what a function writes moves with what it reads, at one solution: the partials it declares against the reads that move, and,
//! for a read it declares none against, the central difference of the function along that motion. The reads that move are the
//! unknowns, the discrete reals and the time, and the limits, whose motion is that of their unlimited inputs: a limit that reads
//! another moves with it.
//!
//! A partial missing from a value a function differentiates is a true zero only where the function declares the read somewhere
//! ([`FnPlan::differentiated_writes`]); a read declared nowhere is differenced. A motion nothing can compute is an error that names
//! the read, never 0. So is a difference over a jump or a corner, which [`CentralDifference`] tells from a slope: the declared partial of a
//! corner is that of one side, but a difference cannot know which.

use std::collections::HashMap;

use piperine_abi::difference::{CentralDifference, ReadRise};
use piperine_abi::shape::view::ShapeView;

use crate::error::{AnalogError, SolverDomain};

use super::assembly::{AssemblyReads, InstanceState};
use super::cell::RealCell;
use super::convolution::{KernelRead, KernelValue};
use super::plan::{AmbientRead, DeviceInstancePlan, DevicePlanSource, FnPlan, KernelRole};
use super::tangent::{LeafTangent, SensitivityEngine};

/// What moves at one solution, per unit of the param.
#[derive(Clone, Copy, Debug)]
pub(super) struct ReadMotion<'a> {
    /// The unknowns; empty when they are held.
    pub(super) unknowns: &'a [f64],
    /// The reals of each discrete slot; empty when none moves.
    pub(super) slots: &'a [Vec<LeafTangent>],
    /// The time.
    pub(super) time: f64,
    /// The change of the param a difference is relative to.
    pub(super) scale: f64,
}

/// One real a function reads that moves.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MovingReal {
    /// The position of the read.
    read: usize,
    /// The byte of the real in the read.
    byte: usize,
    /// Its derivative.
    motion: f64,
}

/// What the declared partials of one written real give.
#[derive(Clone, Debug, Default)]
struct DeclaredMotion {
    /// The sum of each partial times the motion of its read.
    sum: f64,
    /// The moving reals they name, by position.
    covered: Vec<usize>,
}

/// The writes of a function at one step to either side of the solution, along the motion.
#[derive(Clone, Debug)]
struct DifferenceEnds {
    /// The change of the param from the middle to either.
    step: f64,
    /// The writes ahead.
    ahead: Vec<Vec<u8>>,
    /// The writes behind.
    behind: Vec<Vec<u8>>,
}

/// The writes of a function with one real alone moved.
#[derive(Clone, Debug)]
struct LoneMove {
    /// The value of the real in the middle.
    value: f64,
    /// Its change.
    change: f64,
    /// The writes; `None` where the device refuses the value, far from here.
    writes: Option<Vec<Vec<u8>>>,
}

/// The central differences of a function along the reals one motion moves, called at each step once for all it writes.
#[derive(Clone, Debug)]
struct ReadDifference {
    /// The reals that move.
    moving: Vec<MovingReal>,
    /// What the function reads in the middle.
    input: Vec<u8>,
    /// Its writes there.
    middle: Vec<Vec<u8>>,
    /// Its writes at each step asked for so far.
    ends: Vec<DifferenceEnds>,
    /// Its writes with each of `moving` moved alone, at each step asked for so far.
    alone: Vec<(f64, Vec<LoneMove>)>,
}

/// One function at the solution and along the motion.
#[derive(Clone, Debug, Default)]
struct FunctionMotion {
    /// The reals it reads that move.
    moving: Vec<MovingReal>,
    /// Whether some partial is declared against each of them.
    described: Vec<bool>,
    /// What the declared partials give, by write and byte.
    declared: HashMap<(usize, usize), DeclaredMotion>,
    /// The differences taken so far.
    differences: Vec<ReadDifference>,
}

/// The kernel function of a term of an instance along the motion of that instance. A kernel declares no partial (ABI §7.3, condition 4).
pub(super) struct MovedKernel<'m, 'a> {
    /// The instance.
    instance: &'m mut InstanceMotion<'a>,
    /// The function and its write.
    place: (usize, usize),
}

impl MovedKernel<'_, '_> {
    /// What the function reads at the lag `lag`, and what it writes there.
    fn written(&self, lag: f64) -> Result<(Vec<u8>, Vec<Vec<u8>>), AnalogError> {
        let plan = &self.instance.instance.functions[self.place.0];
        let input = AssemblyReads { lag, ..self.instance.reads }.bytes_of(plan);
        let writes = self.instance.call(plan, &input, None)?.0;
        Ok((input, writes))
    }
}

impl KernelRead for MovedKernel<'_, '_> {
    fn value(&self, lag: f64) -> Result<f64, AnalogError> {
        Ok(RealCell::read(&self.written(lag)?.1[self.place.1]))
    }

    fn moved(&mut self, lag: f64) -> Result<KernelValue, AnalogError> {
        let (input, middle) = self.written(lag)?;
        let value = RealCell::read(&middle[self.place.1]);
        if !value.is_finite() {
            return Err(self.refusal(&format!("gives {value} at the lag {lag}, which has no derivative")));
        }
        let plan = &self.instance.instance.functions[self.place.0];
        let moving = self.instance.moving_reals(plan)?;
        if moving.is_empty() {
            return Ok(KernelValue { value, moved: 0.0 });
        }
        let mut difference = ReadDifference { moving, input, middle, ends: Vec::new(), alone: Vec::new() };
        let moved = self.instance.slope(plan, &mut difference, (self.place.1, 0))?;
        self.instance.note_difference(plan, moved);
        Ok(KernelValue { value, moved })
    }

    fn refusal(&self, detail: &str) -> AnalogError {
        self.instance.refusal(&self.instance.instance.functions[self.place.0], detail)
    }
}

/// One instance at a solution and along a motion.
pub(super) struct InstanceMotion<'a> {
    /// The instance.
    instance: &'a DeviceInstancePlan,
    /// Its state, evaluated at the solution with every limit at its unlimited input.
    state: &'a InstanceState,
    /// What its functions read there.
    reads: AssemblyReads<'a>,
    /// What moves.
    motion: ReadMotion<'a>,
    /// How each limit moves.
    limits: Vec<f64>,
    /// How the output of each term moves, by term (`TermPlan::keeps_output`); `None` until it is told, and for a term that keeps none.
    outputs: Vec<Option<f64>>,
    /// Each function asked for so far.
    functions: Vec<Option<FunctionMotion>>,
    /// Whether a difference of a function gave part of what was asked, and whether one of a kernel did.
    differenced: (bool, bool),
}

impl<'a> InstanceMotion<'a> {
    /// `instance` along `motion`, its limits followed in the order they are written in.
    pub(super) fn new(instance: &'a DeviceInstancePlan, state: &'a InstanceState, reads: AssemblyReads<'a>, motion: ReadMotion<'a>) -> Result<Self, AnalogError> {
        let functions = vec![None; instance.functions.len()];
        let mut moved = InstanceMotion { instance, state, reads, motion, limits: vec![0.0; instance.limits.len()], outputs: vec![None; instance.terms.len()], functions, differenced: (false, false) };
        for &function in &instance.limit_order {
            for (position, limit) in instance.limits.iter().enumerate().filter(|(_, limit)| limit.is_written_by(function)) {
                match limit.proposed {
                    Some((writer, write)) if writer == function => moved.limits[position] = moved.derivative(writer, write, 0)?,
                    Some(_) => {}
                    None => return Err(moved.refusal(&instance.functions[function], &format!("limits `{}` and writes no proposed value of it, so how it moves is unknown", limit.name))),
                }
            }
        }
        Ok(moved)
    }

    /// How the real at `byte` of write `write` of function `function` moves.
    pub(super) fn derivative(&mut self, function: usize, write: usize, byte: usize) -> Result<f64, AnalogError> {
        let plan = &self.instance.functions[function];
        let mut motion = match self.functions[function].take() {
            Some(motion) => motion,
            None => self.function_motion(function)?,
        };
        let declared = motion.declared.get(&(write, byte));
        let open = self.undeclared(plan, &motion, write, declared);
        let mut derivative = declared.map_or(0.0, |declared| declared.sum);
        if !open.is_empty() {
            let difference = self.difference(plan, &mut motion, open, (write, byte))?;
            self.note_difference(plan, difference);
            derivative += difference;
        }
        self.functions[function] = Some(motion);
        if derivative.is_finite() { Ok(derivative) } else { Err(self.refusal(plan, &format!("has a derivative that is not finite: {derivative}"))) }
    }

    /// Tells how the output of term `term` moves, before any function that reads it is asked.
    pub(super) fn tell_output(&mut self, term: usize, moved: f64) {
        self.outputs[term] = Some(moved);
    }

    /// The kernel that write `place.1` of function `place.0` gives, as a convolution reads it along the motion.
    pub(super) fn kernel(&mut self, place: (usize, usize)) -> MovedKernel<'_, 'a> {
        MovedKernel { instance: self, place }
    }

    /// The engine that gave what was asked so far.
    pub(super) fn engine(&self) -> SensitivityEngine {
        match self.differenced {
            (true, _) => SensitivityEngine::StampPerturbation,
            (false, true) => SensitivityEngine::SteadyGainDifference,
            (false, false) => SensitivityEngine::Analytic,
        }
    }

    /// Notes which kind of function a difference that moved something was of.
    fn note_difference(&mut self, plan: &FnPlan, difference: f64) {
        if difference != 0.0 {
            if plan.kernel == KernelRole::None {
                self.differenced.0 = true;
            } else {
                self.differenced.1 = true;
            }
        }
    }

    /// Function `function` along the motion: the reals it reads that move and what its declared partials make of them.
    fn function_motion(&self, function: usize) -> Result<FunctionMotion, AnalogError> {
        let plan = &self.instance.functions[function];
        let moving = self.moving_reals(plan)?;
        if moving.is_empty() {
            return Ok(FunctionMotion::default());
        }
        let positions: HashMap<(usize, usize), usize> = moving.iter().enumerate().map(|(position, real)| ((real.read, real.byte), position)).collect();
        let against: Vec<Option<usize>> = plan.partial_places.iter().map(|place| positions.get(&(place.read, place.read_byte)).copied()).collect();
        let mut described = vec![false; moving.len()];
        let mut declared: HashMap<(usize, usize), DeclaredMotion> = HashMap::new();
        let jacobian = self.jacobian(function, &against)?;
        for ((place, position), partial) in plan.partial_places.iter().zip(&against).zip(jacobian) {
            let Some(position) = *position else { continue };
            described[position] = true;
            let written = declared.entry((place.write, place.write_byte)).or_default();
            written.sum += partial * moving[position].motion;
            written.covered.push(position);
        }
        Ok(FunctionMotion { moving, described, declared, differences: Vec::new() })
    }

    /// The partials of function `function`, those `against` a real that moves computed: from the solve's own last call where it has them
    /// all, else from one more.
    fn jacobian(&self, function: usize, against: &[Option<usize>]) -> Result<Vec<f64>, AnalogError> {
        let (plan, last) = (&self.instance.functions[function], &self.state.functions[function]);
        let seed: Vec<u8> = against.iter().map(|position| u8::from(position.is_some())).collect();
        if seed.iter().all(|wanted| *wanted == 0) {
            return Ok(vec![0.0; seed.len()]);
        }
        let input = self.reads.bytes_of(plan);
        if last.answers(&input) && seed.iter().zip(&plan.seed).all(|(wanted, has)| wanted <= has) {
            return Ok(last.jacobian.clone());
        }
        Ok(self.call(plan, &input, Some(&seed))?.1)
    }

    /// The moving reals no declared partial of the written real accounts for, by position.
    fn undeclared(&self, plan: &FnPlan, motion: &FunctionMotion, write: usize, declared: Option<&DeclaredMotion>) -> Vec<usize> {
        let settled = plan.differentiated_writes[write];
        let covered = |position: &usize| declared.is_some_and(|declared| declared.covered.contains(position)) || (settled && motion.described[*position]);
        (0..motion.moving.len()).filter(|position| !covered(position)).collect()
    }

    /// The reals `plan` reads that move, but for a lag.
    fn moving_reals(&self, plan: &FnPlan) -> Result<Vec<MovingReal>, AnalogError> {
        let mut moving = Vec::new();
        for (read, (source, length)) in plan.reads.iter().enumerate() {
            match *source {
                DevicePlanSource::Unknown(unknown) => moving.push(MovingReal { read, byte: 0, motion: self.motion.unknowns.get(unknown).copied().unwrap_or(0.0) }),
                DevicePlanSource::LimitValue(limit) => moving.push(MovingReal { read, byte: 0, motion: self.limits[limit] }),
                DevicePlanSource::Ambient(AmbientRead::Time) => moving.push(MovingReal { read, byte: 0, motion: self.motion.time }),
                DevicePlanSource::TermOutput(term) => {
                    let motion = self.outputs[term].ok_or_else(|| self.refusal(plan, &format!("reads {}, whose derivative is not known here", self.read_name(plan, read))))?;
                    moving.push(MovingReal { read, byte: 0, motion });
                }
                DevicePlanSource::Slot(slot) => {
                    for leaf in self.leaves(slot) {
                        let byte = leaf.byte as usize;
                        if byte + RealCell::WIDTH > *length {
                            return Err(self.refusal(plan, &format!("reads {}, which has no real at byte {byte}", self.read_name(plan, read))));
                        }
                        moving.push(MovingReal { read, byte, motion: leaf.value });
                    }
                }
                DevicePlanSource::Previous(slot) if !self.leaves(slot).is_empty() => {
                    return Err(self.refusal(plan, &format!("reads {} as it was before its last change, whose derivative nothing keeps", self.read_name(plan, read))));
                }
                // The value a limit held before is only where its limiting starts from, which no converged value depends on.
                _ => {}
            }
        }
        moving.retain(|real| real.motion != 0.0);
        Ok(moving)
    }

    /// The reals of discrete slot `slot` that may move.
    fn leaves(&self, slot: usize) -> &'a [LeafTangent] {
        self.motion.slots.get(slot).map_or(&[], Vec::as_slice)
    }

    /// The slope of the real at `place` along the reals `open`, the others held.
    fn difference(&self, plan: &FnPlan, motion: &mut FunctionMotion, open: Vec<usize>, place: (usize, usize)) -> Result<f64, AnalogError> {
        let moving: Vec<MovingReal> = open.iter().map(|position| motion.moving[*position]).collect();
        let taken = match motion.differences.iter().position(|difference| difference.moving == moving) {
            Some(taken) => taken,
            None => {
                let input = self.reads.bytes_of(plan);
                let middle = self.call(plan, &input, None)?.0;
                motion.differences.push(ReadDifference { moving, input, middle, ends: Vec::new(), alone: Vec::new() });
                motion.differences.len() - 1
            }
        };
        self.slope(plan, &mut motion.differences[taken], place)
    }

    /// The slope of the real at `(write, byte)` of `plan` along `difference`; an error that names the reads where there is none.
    fn slope(&self, plan: &FnPlan, difference: &mut ReadDifference, (write, byte): (usize, usize)) -> Result<f64, AnalogError> {
        let step = CentralDifference::RELATIVE_STEP * self.motion.scale;
        if !(step.is_finite() && step > 0.0) {
            return Err(self.refusal(plan, &format!("declares no partial against {}, and no difference has the scale {}", self.names(plan, &difference.moving), self.motion.scale)));
        }
        let ReadDifference { moving, input, middle, ends, alone } = difference;
        let (moving, input) = (moving.as_slice(), input.as_slice());
        let real = |writes: &[Vec<u8>]| RealCell::read(&writes[write][byte..]);
        let centre = real(middle);
        let first = step;
        let ends = |step: f64| match self.ends_at(plan, (input, moving), ends, step) {
            Ok(ends) => Ok((real(&ends.ahead), real(&ends.behind))),
            // a device may refuse what lies far from here: that step then tells nothing
            Err(_) if step > first => Ok((f64::NAN, f64::NAN)),
            Err(error) => Err(error),
        };
        let reads = |step: f64| {
            let moved = self.moves_at((plan, first), (input, moving), alone, step)?;
            let rise = |moved: &LoneMove| moved.writes.as_deref().map_or(f64::NAN, |writes| real(writes) - centre);
            Ok::<Vec<ReadRise>, AnalogError>(moved.iter().map(|moved| ReadRise { rise: rise(moved), value: moved.value, change: moved.change }).collect())
        };
        let slope = CentralDifference { step, middle: centre }.slope(ends, reads)?;
        slope.ok_or_else(|| self.refusal(plan, &format!("declares no partial against {}, and has no derivative along it here: it jumps, has a corner, is not finite, is too steep, or moves by less than its rounding tells", self.names(plan, moving))))
    }

    /// The writes of `plan` with the reals of `(input, moving)` moved by `step` to either side, from `known` where they are there.
    fn ends_at<'e>(&self, plan: &FnPlan, (input, moving): (&[u8], &[MovingReal]), known: &'e mut Vec<DifferenceEnds>, step: f64) -> Result<&'e DifferenceEnds, AnalogError> {
        let taken = match known.iter().position(|ends| ends.step == step) {
            Some(taken) => taken,
            None => {
                let (ahead, behind) = (self.moved_writes(plan, input, moving, step)?, self.moved_writes(plan, input, moving, -step)?);
                known.push(DifferenceEnds { step, ahead, behind });
                known.len() - 1
            }
        };
        Ok(&known[taken])
    }

    /// The writes of `plan` with each real of `(input, moving)` alone moved by `step`, from `known` where they are there. `first` is the
    /// first step of the difference.
    fn moves_at<'e>(&self, (plan, first): (&FnPlan, f64), (input, moving): (&[u8], &[MovingReal]), known: &'e mut Vec<(f64, Vec<LoneMove>)>, step: f64) -> Result<&'e [LoneMove], AnalogError> {
        let taken = match known.iter().position(|(taken, _)| *taken == step) {
            Some(taken) => taken,
            None => {
                known.push((step, self.moved_alone((plan, first), (input, moving), step)?));
                known.len() - 1
            }
        };
        Ok(&known[taken].1)
    }

    /// The writes of `plan` with each of `moving` alone moved by `step`. A device may refuse what is farther than the step `first`.
    fn moved_alone(&self, (plan, first): (&FnPlan, f64), (input, moving): (&[u8], &[MovingReal]), step: f64) -> Result<Vec<LoneMove>, AnalogError> {
        let lone = |real: &MovingReal| {
            let writes = match self.moved_writes(plan, input, std::slice::from_ref(real), step) {
                Ok(writes) => Some(writes),
                Err(_) if step.abs() > first => None,
                Err(error) => return Err(error),
            };
            Ok::<LoneMove, AnalogError>(LoneMove { value: RealCell::read(&input[Self::place_of(plan, real)..]), change: step * real.motion, writes })
        };
        moving.iter().map(lone).collect()
    }

    /// The writes of `plan` with `moving` moved by `step`.
    fn moved_writes(&self, plan: &FnPlan, input: &[u8], moving: &[MovingReal], step: f64) -> Result<Vec<Vec<u8>>, AnalogError> {
        let called = self.call(plan, &Self::moved_input(plan, input, moving, step), None);
        called.map(|(writes, _)| writes).map_err(|error| {
            let names = self.names(plan, moving);
            AnalogError::cause(SolverDomain::Sensitivity, format!("no partial is declared against {names}, and the difference along it fails"), Box::new(error))
        })
    }

    /// The reads of `plan` that `reals` are in, for an error.
    fn names(&self, plan: &FnPlan, reals: &[MovingReal]) -> String {
        reals.iter().map(|real| self.read_name(plan, real.read)).collect::<Vec<String>>().join(", ")
    }

    /// `input` with each of `moving` moved by `step` times its derivative.
    fn moved_input(plan: &FnPlan, input: &[u8], moving: &[MovingReal], step: f64) -> Vec<u8> {
        let mut moved = input.to_vec();
        for real in moving {
            let at = Self::place_of(plan, real);
            let cell = &mut moved[at..at + RealCell::WIDTH];
            let value = RealCell::read(cell) + step * real.motion;
            cell.copy_from_slice(&value.to_le_bytes());
        }
        moved
    }

    /// The byte of `real` in what `plan` reads.
    fn place_of(plan: &FnPlan, real: &MovingReal) -> usize {
        plan.reads[..real.read].iter().map(|(_, length)| length).sum::<usize>() + real.byte
    }

    /// Calls `plan` on `input`, with buffers of its own: its writes, and the partials `seed` wants.
    fn call(&self, plan: &FnPlan, input: &[u8], seed: Option<&[u8]>) -> Result<(Vec<Vec<u8>>, Vec<f64>), AnalogError> {
        let mut writes: Vec<Vec<u8>> = plan.write_lengths.iter().map(|length| vec![0; *length]).collect();
        let (none, mut partials) = (vec![0; plan.seed.len()], vec![0.0; plan.seed.len()]);
        let called = self.instance.handle.evaluate_packed(plan.function_index, input, &mut writes, seed.unwrap_or(&none), &mut partials);
        called.map_err(|error| AnalogError::device(format!("instance `{}`: function `{}` ({}): {error}", self.instance.path, plan.name, plan.origin)))?;
        Ok((writes, partials))
    }

    /// The refusal of a derivative of `plan`.
    fn refusal(&self, plan: &FnPlan, detail: &str) -> AnalogError {
        AnalogError::without_gradient(format!("instance `{}`: function `{}` ({}) {detail}", self.instance.path, plan.name, plan.origin))
    }

    /// What read `read` of `plan` is, for an error.
    fn read_name(&self, plan: &FnPlan, read: usize) -> String {
        match plan.reads[read].0 {
            DevicePlanSource::Ambient(AmbientRead::Time) => "the time".into(),
            DevicePlanSource::LimitValue(limit) => format!("the limit `{}`", self.instance.limits[limit].name),
            DevicePlanSource::Unknown(unknown) => format!("unknown {unknown}"),
            DevicePlanSource::TermOutput(term) => format!("the output of term `{}`", self.instance.terms[term].name),
            _ => self.pin_name(plan, read).unwrap_or_else(|| format!("read {read}")),
        }
    }

    /// The name of the discrete pin read `read` of `plan` reads; `None` for any other read.
    fn pin_name(&self, plan: &FnPlan, read: usize) -> Option<String> {
        let pin = plan.discrete_reads[read]?;
        let view = ShapeView::of(self.instance.handle.shape()).ok()?;
        view.discrete_pins().find(|(index, _)| *index == pin).map(|(_, pin)| format!("`{}`", pin.name))
    }
}
