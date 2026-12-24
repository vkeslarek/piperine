//! [`PreparedValues`]: the values of an `analog` body that read nothing but params, computed once per change of the params, in
//! `f64`, outside the functions Newton evaluates (`.specs/features/spec-closure/params-once.md`).
//!
//! A side table beside the `Ir`, built once per body and held by its `BodyPlan`: which expressions the functions of the body
//! read from the pin `prepared:values` ([`PreparedItem`]), which statements they leave out, and the steps, in source order,
//! that compute them ([`PreparedStep`]). The `Ir` is as it was.
//!
//! - `constancy`: which locals and statements are constant between two changes of the params;
//! - `demand`: what of the constant is read by code that is not, and so is worth storing, and how its place comes to run;
//! - `equal_values`: which constant expressions are written as another is, and so have its value;
//! - `integer_ranges`: which index lies within its array, whatever the loops around it have reached;
//! - `length`: which code may run long, and so is computed only where its place runs.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use piperine_ir::{Body, DependencyTarget, ExpressionId, Ir, ModelTypeKind, StatementId, ValueType};

use crate::error::PlanError;
use crate::pin::PinLayout;
use crate::plan::{PlanMode, PlanSource, ReadSet};

mod constancy;
mod demand;
mod equal_values;
mod integer_ranges;
mod length;

use constancy::Constancy;
use demand::{Demand, SameLet, SourcePosition, StepConditions};

/// One value the functions of a body read from its prepared pin.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedItem {
    /// The expression whose value it is; every other expression that reads the same value names this item too.
    pub expression: ExpressionId,
    /// The byte of the pin the value begins at.
    pub offset: u32,
    /// How many bytes the value has.
    pub width: u32,
    /// The slot of the fault that computing it may hold; `None` for a value that cannot fault.
    pub slot: Option<u32>,
}

/// What one step of the computation runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreparedCode {
    /// A statement of the body: it binds or writes the locals later steps read.
    Statement(StatementId),
    /// The value of the item at this index.
    Item(u32),
    /// The local `local` bound to the value the local `value` holds: their `let`s are written alike.
    Same {
        /// The local bound.
        local: u32,
        /// The local whose value it is.
        value: u32,
    },
}

/// A constant test a step stands under: the value of an item, a `bool` an earlier step computes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreparedTest {
    /// The item.
    pub item: u32,
    /// The value under which the step runs.
    pub outcome: bool,
}

/// One step of the computation of the prepared values.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedStep {
    /// What it runs.
    pub code: PreparedCode,
    /// The slot its fault is held in: a step that can fault, that may not run, or that reads a local such a step writes. `None`
    /// for a step that runs as it is, a copy of a local too, which gives an attempt where that local is one.
    pub slot: Option<u32>,
    /// The locals it reads or writes whose value an earlier step may have failed to give, in index order.
    pub attempted: Vec<u32>,
    /// The locals bound before it that it writes, in index order.
    pub written: Vec<u32>,
    /// The locals later steps read from it: the one it binds and those it writes, in index order.
    pub given: Vec<u32>,
    /// The tests it runs under, the outermost first; none for straight-line code that cannot fault, which runs whatever they are.
    pub tests: Vec<PreparedTest>,
    /// Whether its fault ends the run of the block, for a later step that waits.
    pub stops: bool,
    /// Whether it may run long, and so runs only when the params pass their checks and no step before it that stops faulted.
    pub waits: bool,
}

/// The values of one body that are computed once per change of its params.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PreparedValues {
    /// The stored values, in the order of their bytes.
    items: Vec<PreparedItem>,
    /// The item each expression reads its value from.
    expressions: BTreeMap<ExpressionId, u32>,
    /// The statements the functions leave out, each with the slot of the fault it raised where it stood.
    omitted: BTreeMap<StatementId, Option<u32>>,
    /// The computation, in source order.
    steps: Vec<PreparedStep>,
    /// How many steps hold a fault slot.
    slots: u32,
    /// What the computation reads.
    reads: BTreeSet<PlanSource>,
    /// The params whose `where` is judged before a step that waits runs, in index order; none when no step waits.
    checks: Vec<u32>,
}

impl PreparedValues {
    /// The prepared values of `body`; none for a body that has nothing worth storing. What reads one of the params `moving` is not
    /// prepared: the pin holds bytes, which end a tangent, so a function that is differentiated against a param computes what
    /// follows it. That none is read here after all is asked again of the finished table, and refused by name.
    pub(crate) fn of(body: Body<'_>, moving: &BTreeSet<u32>) -> Result<PreparedValues, PlanError> {
        let mut constancy = Constancy::of(body, moving);
        let mut demand = Demand::of(body, &constancy);
        // each pass takes at least one local out of the constant ones
        while !demand.left().is_empty() {
            constancy.leave(demand.left());
            demand = Demand::of(body, &constancy);
        }
        let values = PreparedLayout::new(body.ir(), &constancy, demand).values();
        // what the checks of the params read is not among these: a check decides whether a run begins, not what a value is
        if let Some(param) = moving.iter().find(|param| values.reads.contains(&PlanSource::Param(**param))) {
            let name = body.params().get(*param as usize).map_or("", |param| param.name.as_str());
            return Err(PlanError::without_gradient(body.name(), format!("a prepared value reads param `{name}`, whose derivative ends in it")));
        }
        Ok(values.judged(body))
    }

    /// These values with the checks of the params of `body`, when a step waits: a run refuses params that fail one before anything
    /// reads them, so no such step may run on them.
    fn judged(mut self, body: Body<'_>) -> PreparedValues {
        if self.steps.iter().any(|step| step.waits) {
            self.checks = (0u32..).zip(body.params()).filter(|(_, param)| param.check.is_some()).map(|(index, _)| index).collect();
            for param in &self.checks {
                self.reads.extend(ReadSet::target(body, DependencyTarget::Check(*param)).0);
            }
        }
        self
    }

    /// The params whose `where` is judged before a step that waits runs.
    pub fn checks(&self) -> &[u32] {
        &self.checks
    }

    /// The bytes a value of type `ty` takes when it is stored; `None` for a type that is not: numbers and `bool`, and arrays,
    /// tuples and structs of them, are. A value of another type stays in the functions, which read what of it can be stored.
    pub fn width(ir: &Ir, ty: &ValueType) -> Option<u32> {
        StorableType::width(ir, ty)
    }

    /// Whether a value of type `ty` is stored, as [`Self::width`] says, without laying its bytes out: a value of an array of thousands of
    /// parts has as many leaves.
    pub fn stores(ir: &Ir, ty: &ValueType) -> bool {
        StorableType::holds(ir, ty)
    }

    /// Whether the body prepares nothing: no value to store and no fault to raise in the place of a statement left out.
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// The stored values, in the order of their bytes.
    pub fn items(&self) -> &[PreparedItem] {
        &self.items
    }

    /// The item expression `e` reads its value from; `None` for an expression the function evaluates.
    pub fn item(&self, e: ExpressionId) -> Option<&PreparedItem> {
        self.expressions.get(&e).and_then(|index| self.items.get(*index as usize))
    }

    /// Whether the functions leave out `statement`: `Some` of the slot whose fault is raised where it stood, if it can fault.
    pub fn omitted(&self, statement: StatementId) -> Option<Option<u32>> {
        self.omitted.get(&statement).copied()
    }

    /// The computation, in source order.
    pub fn steps(&self) -> &[PreparedStep] {
        &self.steps
    }

    /// Whether computing the values can fault: the pin then ends in the marks of the faults it holds.
    pub fn can_fault(&self) -> bool {
        self.slots > 0
    }

    /// The size of the pin in bytes: the values one after another, then the marks of the faults.
    pub fn size(&self) -> u32 {
        self.faults().end
    }

    /// The bytes of the pin that mark the faults it holds, one bit a slot, the first slot in the lowest bit of the last byte.
    pub fn faults(&self) -> Range<u32> {
        let values = self.items.last().map_or(0, |item| item.offset + item.width);
        values..values + self.slots.div_ceil(8)
    }

    /// What the computation reads: params, session parameters and the `GLOBAL` pins of the temperature and the analysis.
    pub fn reads(&self) -> &BTreeSet<PlanSource> {
        &self.reads
    }

    /// `set`, the reads of a function of `mode`, with the pin when the function may read a prepared value, and with what the
    /// computation reads when it can fault: a function that reads a value whose fault is held computes it again, for its message.
    pub(crate) fn read_by(&self, mode: PlanMode, mut set: ReadSet) -> ReadSet {
        if self.is_empty() || !mode.reads_prepared() {
            return set;
        }
        set.0.insert(PlanSource::Prepared);
        if self.can_fault() {
            set.0.extend(self.reads.iter().copied());
        }
        set
    }
}

/// The types a prepared value may have.
pub(crate) struct StorableType;

impl StorableType {
    /// The most parts of a tuple the runtime lays out (`runtime::Carried`).
    const PARTS: usize = 12;

    /// The bytes a value of `ty` takes in the pin; `None` for a type that is not stored: only numbers, `bool`, and arrays, tuples
    /// and structs of them are.
    pub(crate) fn width(ir: &Ir, ty: &ValueType) -> Option<u32> {
        Self::holds(ir, ty).then(|| PinLayout::in_ir(ir, ty)).flatten().map(|layout| layout.size()).filter(|width| *width > 0)
    }

    /// Whether `ty` is made of numbers and `bool`s alone, with no part of no bytes.
    fn holds(ir: &Ir, ty: &ValueType) -> bool {
        match ty {
            ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128 | ValueType::Bool | ValueType::UnsignedInteger(_) | ValueType::Integer(_) => true,
            ValueType::Array(element, count) => *count > 0 && Self::holds(ir, element),
            ValueType::Tuple(parts) => (1..=Self::PARTS).contains(&parts.len()) && parts.iter().all(|part| Self::holds(ir, part)),
            ValueType::Struct(id) => {
                let data = ir.type_data(*id);
                data.repr.is_derived() && matches!(&data.kind, ModelTypeKind::Struct { fields, .. } if !fields.is_empty() && fields.iter().all(|(_, field)| Self::holds(ir, field)))
            }
            ValueType::Enum(_) | ValueType::Text | ValueType::Unit | ValueType::Fn(..) => false,
        }
    }
}

/// Lays out what the functions of a body ask for: the steps in source order, their fault slots and the bytes of the values.
struct PreparedLayout<'c, 'ir> {
    ir: &'ir Ir,
    constancy: &'c Constancy<'ir>,
    demand: Demand,
    values: PreparedValues,
    /// The locals whose value a step so far may have failed to give.
    attempted: BTreeSet<u32>,
}

/// What a step runs reaches outside itself.
struct StepReach {
    /// The locals it reads or writes.
    free: BTreeSet<u32>,
    /// The locals bound before it that it writes.
    written: BTreeSet<u32>,
    /// The local it binds.
    bound: Option<u32>,
    /// How it runs.
    conditions: StepConditions,
}

impl<'c, 'ir> PreparedLayout<'c, 'ir> {
    /// The layout of `demand`.
    fn new(ir: &'ir Ir, constancy: &'c Constancy<'ir>, demand: Demand) -> Self {
        PreparedLayout { ir, constancy, demand, values: PreparedValues::default(), attempted: BTreeSet::new() }
    }

    /// The table of the body.
    fn values(mut self) -> PreparedValues {
        let mut slot_of = BTreeMap::new();
        for code in self.ordered() {
            let step = self.step(code);
            if let PreparedCode::Statement(statement) = code {
                slot_of.insert(statement, step.slot);
            }
            self.reads_of(code);
            self.values.steps.push(step);
        }
        // only a step that waits asks whether one before it stopped
        let last = self.values.steps.iter().rposition(|step| step.waits).unwrap_or(0);
        self.values.steps.iter_mut().skip(last).for_each(|step| step.stops = false);
        for statement in self.demand.omitted() {
            let computed = self.demand.computed_by(statement);
            let raised = self.ir.statement_can_fault(statement).then(|| slot_of.get(&computed).copied().flatten()).flatten();
            self.values.omitted.insert(statement, raised);
        }
        self.values.expressions = std::mem::take(&mut self.demand.expressions);
        self.values
    }

    /// What the computation runs, in source order: the statements the values need and those whose fault is to be known, then
    /// each value where it is first read.
    fn ordered(&self) -> Vec<PreparedCode> {
        let mut needed: BTreeSet<StatementId> = self.demand.faulting(self.ir);
        let mut open: Vec<u32> = needed.iter().flat_map(|statement| self.constancy.statement(*statement).touched()).collect();
        open.extend(self.demand.items.iter().flat_map(|item| self.constancy.expression(item.expression).free.iter().copied()));
        let mut seen = BTreeSet::new();
        while let Some(local) = open.pop() {
            if !seen.insert(local) {
                continue;
            }
            for statement in self.constancy.definers(local) {
                if let Some(same) = self.demand.same(statement) {
                    needed.insert(statement);
                    open.push(same.value);
                } else if needed.insert(statement) {
                    open.extend(self.constancy.statement(statement).touched());
                }
            }
        }
        let mut placed: Vec<(SourcePosition, PreparedCode)> = needed.into_iter().map(|statement| (self.demand.position(statement).clone(), self.demand.same(statement).map_or(PreparedCode::Statement(statement), SameLet::code))).collect();
        placed.extend(self.demand.items.iter().zip(0u32..).map(|(item, index)| (item.position.clone(), PreparedCode::Item(index))));
        placed.sort_by(|(first, _), (second, _)| first.cmp(second));
        placed.into_iter().map(|(_, code)| code).collect()
    }

    /// What `code` reaches, and how it runs.
    fn reach(&self, code: PreparedCode) -> StepReach {
        match code {
            PreparedCode::Statement(statement) => {
                let reach = self.constancy.statement(statement);
                StepReach { free: reach.free.clone(), written: reach.written.clone(), bound: reach.binds, conditions: self.demand.conditions(statement).clone() }
            }
            PreparedCode::Item(index) => {
                let item = &self.demand.items[index as usize];
                StepReach { free: self.constancy.expression(item.expression).free.clone(), written: BTreeSet::new(), bound: None, conditions: item.conditions.clone() }
            }
            PreparedCode::Same { local, value } => StepReach { free: BTreeSet::from([value]), written: BTreeSet::new(), bound: Some(local), conditions: StepConditions::default() },
        }
    }

    /// The step that runs `code` after those laid out so far. One that may run long runs only where its place would have run it.
    /// Any other may run out of the conditions that are not constant its code stands under, so what such a condition kept from
    /// faulting may fault here: the step holds a slot, whose fault only the code that reads the value raises. The item it computes,
    /// if it is one, takes its bytes later (`place`).
    fn step(&mut self, code: PreparedCode) -> PreparedStep {
        let StepReach { free, written, bound, conditions } = self.reach(code);
        let attempted: Vec<u32> = free.intersection(&self.attempted).copied().collect();
        // a step that copies a local runs as it is, and gives an attempt where that local is one
        let copies = matches!(code, PreparedCode::Same { .. });
        let slot = (!copies && (conditions.faults || conditions.long || !attempted.is_empty())).then(|| {
            self.values.slots += 1;
            self.values.slots - 1
        });
        let given: BTreeSet<u32> = written.iter().copied().chain(bound).collect();
        if slot.is_some() || !attempted.is_empty() {
            self.attempted.extend(&given);
        }
        if let PreparedCode::Item(index) = code {
            self.place(index, slot);
        }
        let tests = conditions.tests.iter().map(|(item, outcome)| PreparedTest { item: *item, outcome: *outcome }).collect();
        PreparedStep { code, slot, attempted, written: written.into_iter().collect(), given: given.into_iter().collect(), tests, stops: conditions.stops, waits: conditions.long }
    }

    /// Gives item `index` the next bytes of the pin.
    fn place(&mut self, index: u32, slot: Option<u32>) {
        let item = &self.demand.items[index as usize];
        let offset = self.values.items.last().map_or(0, |last| last.offset + last.width);
        self.values.items.push(PreparedItem { expression: item.expression, offset, width: item.width, slot });
    }

    /// Adds what `code` reads to what the computation reads.
    fn reads_of(&mut self, code: PreparedCode) {
        let reads = match code {
            PreparedCode::Statement(statement) => &self.constancy.statement(statement).sources,
            PreparedCode::Item(index) => &self.constancy.expression(self.demand.items[index as usize].expression).sources,
            // what the value read is by the step that computed it
            PreparedCode::Same { .. } => return,
        };
        self.values.reads.extend(reads.iter().copied());
    }
}
