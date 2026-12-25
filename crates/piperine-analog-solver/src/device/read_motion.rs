//! How what a function writes moves with what it reads, at one solution: the partials it declares against the reads that move, and,
//! for a read it declares none against, the central difference of the function along that motion. The reads that move are the
//! unknowns, the discrete reals and the time, and the limits, whose motion is that of their unlimited inputs: a limit that reads
//! another moves with it.
//!
//! A partial missing from a value a function differentiates is a true zero only where the function declares the read somewhere
//! ([`FnPlan::differentiated_writes`]); a read declared nowhere is differenced. A motion nothing can compute is an error that names
//! the read, never 0. So is a difference over a jump or a corner, which [`CentralDifference`] tells from a slope. The declared partial of a
//! corner is that of one side: along the whole motion of a solution, [`InstanceMotion::side_difference`] tells whether the other has the same.

mod sides;

use std::collections::HashMap;

use piperine_abi::difference::{CentralDifference, MovedFunction, MovedRead};
use piperine_abi::shape::view::ShapeView;

use crate::error::{AnalogError, SolverDomain};

use super::assembly::{AssemblyReads, InstanceState};
use super::cell::RealCell;
use super::convolution::{KernelRead, KernelValue};
use super::plan::{AmbientRead, DeviceInstancePlan, DevicePlanSource, FnPlan, KernelRole};
use super::tangent::{LeafTangent, SensitivityEngine};

use sides::SideCalls;

/// What moves at one solution, per unit of the param.
#[derive(Clone, Copy, Debug)]
pub(super) struct ReadMotion<'a> {
    /// The unknowns; empty when they are held.
    pub(super) unknowns: &'a [f64],
    /// The reals of each discrete slot; empty when none moves.
    pub(super) slots: &'a [Vec<LeafTangent>],
    /// The absolute tolerance Newton holds each unknown to; empty before a run says it.
    pub(super) tolerances: &'a [f64],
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

/// The reals that were moved, each by its position and the bits of its change.
type MovedBits = Vec<(usize, u64)>;

/// The central differences of a function along the reals one motion moves, called once for all it writes at each move.
#[derive(Clone, Debug)]
struct ReadDifference {
    /// The reals that move.
    moving: Vec<MovingReal>,
    /// What the function reads in the middle.
    input: Vec<u8>,
    /// Its writes there.
    middle: Vec<Vec<u8>>,
    /// Its writes with some of `moving` moved, by what each was moved by; `None` where the device refuses the values, far from here.
    moved: HashMap<MovedBits, Option<Vec<Vec<u8>>>>,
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
    /// The calls made to the sides of the solution so far.
    sides: SideCalls,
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
        let mut difference = ReadDifference { moving, input, middle, moved: HashMap::new() };
        let moved = self.instance.slope(plan, &mut difference, (self.place.1, 0))?;
        self.instance.note_difference(plan, moved);
        Ok(KernelValue { value, moved })
    }

    fn refusal(&self, detail: &str) -> AnalogError {
        self.instance.refusal(&self.instance.instance.functions[self.place.0], detail)
    }
}

/// One real a function writes, as a function of the reals it is differenced along.
struct WrittenReal<'w, 'a> {
    /// The instance.
    instance: &'w InstanceMotion<'a>,
    /// The function.
    plan: &'w FnPlan,
    /// Its differences.
    difference: &'w mut ReadDifference,
    /// The write, and the byte of the real in it.
    place: (usize, usize),
    /// The first step of the param. A device may refuse what lies farther from here.
    first: f64,
}

impl WrittenReal<'_, '_> {
    /// Whether one of `moves` is longer than that of the first step.
    fn is_far(&self, moves: &[(usize, f64)]) -> bool {
        moves.iter().any(|(position, change)| change.abs() > (self.first * self.difference.moving[*position].motion).abs())
    }
}

impl MovedFunction for WrittenReal<'_, '_> {
    type Error = AnalogError;

    fn reads(&self) -> Vec<MovedRead> {
        let ReadDifference { moving, input, .. } = &*self.difference;
        let value = |real: &MovingReal| RealCell::read(&input[InstanceMotion::place_of(self.plan, real)..]);
        moving.iter().map(|real| MovedRead { value: value(real), motion: real.motion, tolerance: self.instance.tolerance(self.plan, real.read) }).collect()
    }

    fn moved(&mut self, moves: &[(usize, f64)]) -> Result<f64, AnalogError> {
        let key: MovedBits = moves.iter().map(|(position, change)| (*position, change.to_bits())).collect();
        if !self.difference.moved.contains_key(&key) {
            let writes = match self.instance.moved_writes(self.plan, self.difference, moves) {
                Ok(writes) => Some(writes),
                Err(_) if self.is_far(moves) => None,
                Err(error) => return Err(error),
            };
            self.difference.moved.insert(key.clone(), writes);
        }
        let (write, byte) = self.place;
        Ok(self.difference.moved[&key].as_ref().map_or(f64::NAN, |writes| RealCell::read(&writes[write][byte..])))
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
    pub(super) fn note_output(&mut self, term: usize, moved: f64) {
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
        Ok(FunctionMotion { moving, described, declared, ..FunctionMotion::default() })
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
                motion.differences.push(ReadDifference { moving, input, middle, moved: HashMap::new() });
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
        let middle = RealCell::read(&difference.middle[write][byte..]);
        let slope = CentralDifference { step, middle }.slope(&mut WrittenReal { instance: self, plan, difference, place: (write, byte), first: step })?;
        slope.ok_or_else(|| self.refusal(plan, &format!("declares no partial against {}, and has no derivative along it here: it jumps, has a corner, is not finite, is too steep, or moves by less than its rounding tells", self.names(plan, &difference.moving))))
    }

    /// The writes of `plan` with the real at each position of `moves` moved by the number beside it.
    fn moved_writes(&self, plan: &FnPlan, difference: &ReadDifference, moves: &[(usize, f64)]) -> Result<Vec<Vec<u8>>, AnalogError> {
        let mut input = difference.input.clone();
        for (position, change) in moves {
            let at = Self::place_of(plan, &difference.moving[*position]);
            let cell = &mut input[at..at + RealCell::WIDTH];
            let value = RealCell::read(cell) + change;
            cell.copy_from_slice(&value.to_le_bytes());
        }
        self.call(plan, &input, None).map(|(writes, _)| writes).map_err(|error| {
            let names = self.names(plan, moves.iter().map(|(position, _)| &difference.moving[*position]));
            AnalogError::cause(SolverDomain::Sensitivity, format!("no partial is declared against {names}, and the difference along it fails"), Box::new(error))
        })
    }

    /// The absolute tolerance Newton holds what the read `read` of `plan` gives to, that of a limit being the largest of the unknowns it
    /// follows; 0 of what no solve finds.
    fn tolerance(&self, plan: &FnPlan, read: usize) -> f64 {
        let of = |unknown: usize| self.motion.tolerances.get(unknown).copied().unwrap_or(0.0);
        match plan.reads[read].0 {
            DevicePlanSource::Unknown(unknown) => of(unknown),
            DevicePlanSource::LimitValue(limit) => self.instance.limits[limit].columns.iter().filter_map(|column| column.index()).map(of).fold(0.0, f64::max),
            _ => 0.0,
        }
    }

    /// The reads of `plan` that `reals` are in, for an error.
    fn names<'r>(&self, plan: &FnPlan, reals: impl IntoIterator<Item = &'r MovingReal>) -> String {
        reals.into_iter().map(|real| self.read_name(plan, real.read)).collect::<Vec<String>>().join(", ")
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
