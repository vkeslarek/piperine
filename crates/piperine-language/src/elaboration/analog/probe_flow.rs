//! What each value of an `analog` block depends on of the solve: the probe, the branch flow, the derivative (a `ddt` or a `ddx`) or the `limit` value it
//! was computed from, carried in the order the block runs, through the locals it assigns, the parts of an aggregate and the
//! choices an assignment stands under. `selectors.rs` asks it for the conditions that enclose a contribution (§11 rule 3).
//!
//! A part of a tuple, a struct, a variant or an array at a constant index has reads of its own, so a flag held beside a probe reads
//! none. A loop is walked until what its locals read settles, and a call through the body of its function, so a function that reads
//! only such a flag (`Option::is_some`) reads no probe either.

use std::collections::{BTreeMap, HashMap};

use piperine_ir::{Expression, ExpressionId as LoweredExpr, FunctionId, Place, Projection, Statement, StatementId as LoweredStmt};

use super::AnalogLowering;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::stack::Stack;

/// One part of an aggregate.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ValuePart {
    /// The field of a struct or a tuple, or the element of an array, at this place.
    Item(u32),
    /// The field at the second place of the variant at the first.
    Payload(u32, u32),
}

/// What one value depends on.
#[derive(Clone, Default, PartialEq)]
struct ProbeReads {
    /// What the whole of it was computed from, as a diagnostic names it.
    whole: Option<String>,
    /// What each part of it was computed from besides.
    parts: BTreeMap<ValuePart, ProbeReads>,
}

impl ProbeReads {
    /// A value computed as one from `read`.
    fn of(read: Option<String>) -> ProbeReads {
        ProbeReads { whole: read, parts: BTreeMap::new() }
    }

    /// The first thing the value or a part of it depends on.
    fn any(&self) -> Option<String> {
        self.whole.clone().or_else(|| self.parts.values().find_map(ProbeReads::any))
    }

    /// The part `part` of the value.
    fn part(&self, part: ValuePart) -> ProbeReads {
        self.parts.get(&part).cloned().unwrap_or_default().under(self.whole.clone())
    }

    /// The value where `choice` decided that it is this one.
    fn under(mut self, choice: Option<String>) -> ProbeReads {
        self.whole = self.whole.or(choice);
        self
    }

    /// The value that is this one or `other`.
    fn or(mut self, other: ProbeReads) -> ProbeReads {
        self.whole = self.whole.or(other.whole);
        for (part, reads) in other.parts {
            let joined = self.parts.remove(&part).unwrap_or_default().or(reads);
            self.parts.insert(part, joined);
        }
        self
    }

    /// The value once `given` was assigned to the place `path` leads to in it; a step of `None` is an element the run chooses.
    fn with(mut self, path: &[Option<ValuePart>], given: ProbeReads) -> ProbeReads {
        match path.split_first() {
            None => given,
            Some((Some(part), rest)) => {
                let held = self.parts.remove(part).unwrap_or_default().with(rest, given);
                self.parts.insert(*part, held);
                self
            }
            Some((None, _)) => self.under(given.any()),
        }
    }
}

/// The walk of an `analog` block.
pub(super) struct ProbeFlow<'p, 'e, 'd, 't> {
    /// The lowering that holds the block.
    analog: &'p AnalogLowering<'e, 'd, 't>,
    /// The scope of the block.
    scope: &'p ElaboratorScope,
    /// What each local depends on here.
    locals: BTreeMap<u32, ProbeReads>,
    /// What each local written since an arm or a loop was entered depended on before, for the innermost last; `None` for one
    /// that had no value.
    written: Vec<BTreeMap<u32, Option<ProbeReads>>>,
    /// What the choices around the code being walked depend on.
    choices: Vec<Option<String>>,
    /// What decides whether each open loop is left early, and what a `break` gives, the innermost last.
    exits: Vec<Option<String>>,
    /// What each condition of an `if` depends on.
    conditions: HashMap<LoweredExpr, Option<String>>,
    /// The functions whose bodies are being walked, the innermost last; none in the block itself.
    calls: Vec<FunctionId>,
    /// What each `return` of the function being walked gives.
    returned: ProbeReads,
}

impl<'p, 'e, 'd, 't> ProbeFlow<'p, 'e, 'd, 't> {
    /// The walk of `block`, read in `scope`, to its end.
    pub(super) fn through(analog: &'p AnalogLowering<'e, 'd, 't>, scope: &'p ElaboratorScope, block: &[LoweredStmt]) -> Self {
        let mut flow = ProbeFlow::over(analog, scope, BTreeMap::new(), Vec::new());
        flow.run(block);
        flow
    }

    /// A walk of code whose locals are `locals`, inside the bodies of `calls`, with nothing walked.
    fn over(analog: &'p AnalogLowering<'e, 'd, 't>, scope: &'p ElaboratorScope, locals: BTreeMap<u32, ProbeReads>, calls: Vec<FunctionId>) -> Self {
        ProbeFlow { analog, scope, locals, written: Vec::new(), choices: Vec::new(), exits: Vec::new(), conditions: HashMap::new(), calls, returned: ProbeReads::default() }
    }

    /// What `condition` depends on where it chooses an arm. The flag of an exit of an unrolled loop stands for no `if` of its own:
    /// it is read as the block left it.
    pub(super) fn condition(&mut self, condition: LoweredExpr) -> Option<String> {
        match self.conditions.get(&condition) {
            Some(read) => read.clone(),
            None => self.value(condition).any(),
        }
    }

    /// Walks `statements` in order.
    fn run(&mut self, statements: &[LoweredStmt]) {
        for statement in statements {
            let analog = self.analog;
            match analog.state.builder.statement_kind(*statement) {
                Some(Statement::Let { local, initial_value }) => {
                    let given = self.value(*initial_value);
                    self.write(*local, given);
                }
                Some(Statement::Assign { place, operator, value }) => self.assign(place, operator.is_some(), *value),
                Some(other) => {
                    for operand in other.operands() {
                        self.value(operand);
                    }
                }
                None => {}
            }
        }
    }

    /// `place = value`, or `place op= value` when `over` what it held, under the choices around it.
    fn assign(&mut self, place: &Place, over: bool, value: LoweredExpr) {
        let mut given = self.value(value);
        let held = self.local(place.local);
        if over {
            given = ProbeReads::of(given.any().or(held.any()));
        }
        let mut path = Vec::with_capacity(place.path.len());
        for step in &place.path {
            path.push(match step {
                Projection::Field(field) => Some(ValuePart::Item(*field)),
                Projection::Index(index) => {
                    let read = self.value(*index).any();
                    given = given.under(read);
                    self.element(*index)
                }
            });
        }
        let given = given.under(self.choices.iter().flatten().next().cloned());
        self.write(place.local, held.with(&path, given));
    }

    /// The element a constant `index` names; `None` for one the run chooses.
    fn element(&self, index: LoweredExpr) -> Option<ValuePart> {
        match self.analog.state.builder.expression_kind(index)? {
            Expression::Integer(place) => u32::try_from(*place).ok().map(ValuePart::Item),
            _ => None,
        }
    }

    /// The local `local` holds a value of `reads` from here on.
    fn write(&mut self, local: u32, reads: ProbeReads) {
        let before = self.locals.insert(local, reads);
        if let Some(written) = self.written.last_mut() {
            written.entry(local).or_insert(before);
        }
    }

    /// What the local `local` depends on; one bound outside the block, what its initializer does.
    fn local(&mut self, local: u32) -> ProbeReads {
        if let Some(held) = self.locals.get(&local) {
            return held.clone();
        }
        // a local of a function has no value outside its body
        if !self.calls.is_empty() {
            return ProbeReads::default();
        }
        let Some(initial) = self.scope.values.local_initializers.get(&local).copied() else { return ProbeReads::default() };
        let held = self.value(initial);
        self.write(local, held.clone());
        held
    }

    /// Ends the arm or the loop entered last: what each local written in it depended on before. The code around it wrote them too.
    fn close(&mut self) -> BTreeMap<u32, Option<ProbeReads>> {
        let closed = self.written.pop().unwrap_or_default();
        if let Some(around) = self.written.last_mut() {
            for (local, before) in &closed {
                around.entry(*local).or_insert_with(|| before.clone());
            }
        }
        closed
    }

    /// What the lowered `expression` depends on, its statements walked.
    fn value(&mut self, expression: LoweredExpr) -> ProbeReads {
        Stack::deep(|| self.value_of_form(expression))
    }

    /// [`Self::value`] by the form of the expression.
    fn value_of_form(&mut self, expression: LoweredExpr) -> ProbeReads {
        let analog = self.analog;
        let Some(form) = analog.state.builder.expression_kind(expression) else { return ProbeReads::default() };
        // the derivative of a value linear in the probe is a number, and still a result of `ddx`
        if analog.state.analog.derivatives.contains(&expression) {
            return ProbeReads::of(Some("a `ddx` result".to_string()));
        }
        if let Some(read) = analog.solve_read(self.scope, form) {
            return ProbeReads::of(Some(read));
        }
        match form {
            Expression::Local(local) => self.local(*local),
            Expression::If { condition, then, otherwise } => self.choice(*condition, *then, *otherwise),
            Expression::Block { statements, value } => {
                self.run(statements);
                value.map(|value| self.value(value)).unwrap_or_default()
            }
            Expression::Tuple(parts) | Expression::Array(parts) | Expression::StructOf { fields: parts, .. } => self.aggregate(parts, ValuePart::Item),
            Expression::VariantOf { variant, fields, .. } => self.aggregate(fields, |field| ValuePart::Payload(*variant, field)),
            Expression::Field { expression, index } => self.value(*expression).part(ValuePart::Item(*index)),
            Expression::VariantField { expression, variant, field } | Expression::Unwrap { expression, variant, field, .. } => self.value(*expression).part(ValuePart::Payload(*variant, *field)),
            Expression::Index { expression, index } => {
                let (whole, chosen) = (self.value(*expression), self.value(*index).any());
                match self.element(*index) {
                    Some(part) => whole.part(part),
                    None => ProbeReads::of(chosen.or(whole.any())),
                }
            }
            // the variant a value is reads none of its payload, and the length of an array none of its elements
            Expression::IsVariant { expression, .. } => ProbeReads::of(self.value(*expression).whole),
            Expression::Length(array) => {
                self.value(*array);
                ProbeReads::default()
            }
            Expression::Loop { body } => self.looped(None, None, body),
            Expression::While { condition, body } => self.looped(None, Some(*condition), body),
            Expression::ForRange { local, low, high, body, .. } => {
                let (low, high) = (self.value(*low).any(), self.value(*high).any());
                let range = low.or(high);
                self.write(*local, ProbeReads::of(range.clone()));
                self.looped(range, None, body)
            }
            Expression::Break(value) => {
                let given = value.map(|value| self.value(value)).unwrap_or_default();
                self.leave(given.any(), 1)
            }
            Expression::Continue => self.leave(None, 1),
            Expression::Return(value) => {
                let given = value.map(|value| self.value(value)).unwrap_or_default();
                let read = given.any();
                let given = given.under(self.choices.iter().flatten().next().cloned());
                self.returned = std::mem::take(&mut self.returned).or(given);
                self.leave(read, usize::MAX)
            }
            Expression::Call { function, arguments } => self.call(*function, arguments),
            _ => ProbeReads::of(form.operands().into_iter().fold(None, |read, operand| read.or(self.value(operand).any()))),
        }
    }

    /// The call of `function` with `arguments`: what its body computes from them. A recursive call depends on all it is given.
    fn call(&mut self, function: FunctionId, arguments: &[LoweredExpr]) -> ProbeReads {
        let given: Vec<ProbeReads> = arguments.iter().map(|argument| self.value(*argument)).collect();
        let read = given.iter().find_map(ProbeReads::any);
        if read.is_none() {
            return ProbeReads::default();
        }
        let Some(body) = self.analog.state.functions.variants.body(&self.analog.state.builder, function).filter(|_| !self.calls.contains(&function)) else { return ProbeReads::of(read) };
        let calls = self.calls.iter().copied().chain([function]).collect();
        let mut callee = ProbeFlow::over(self.analog, self.scope, (0u32..).zip(given).collect(), calls);
        let value = callee.value(body);
        value.or(callee.returned)
    }

    /// An aggregate of `parts`, each standing at the place `at` gives for its position.
    fn aggregate(&mut self, parts: &[LoweredExpr], at: impl Fn(u32) -> ValuePart) -> ProbeReads {
        let parts = (0u32..).zip(parts).map(|(position, part)| (at(position), self.value(*part))).collect();
        ProbeReads { whole: None, parts }
    }

    /// `if condition { then } else { otherwise }`: the value and each local written in an arm are those of either arm, and
    /// the condition decides which.
    fn choice(&mut self, condition: LoweredExpr, then: LoweredExpr, otherwise: LoweredExpr) -> ProbeReads {
        let read = self.value(condition).any();
        let judged = self.conditions.entry(condition).or_default();
        *judged = judged.take().or(read.clone());
        self.choices.push(read.clone());
        self.written.push(BTreeMap::new());
        let taken = self.value(then);
        let mut after_taken = BTreeMap::new();
        for (local, before) in self.close() {
            let now = match before {
                Some(before) => self.locals.insert(local, before),
                None => self.locals.remove(&local),
            };
            after_taken.insert(local, now.unwrap_or_default());
        }
        self.written.push(BTreeMap::new());
        let skipped = self.value(otherwise);
        for (local, before) in self.close() {
            after_taken.entry(local).or_insert_with(|| before.unwrap_or_default());
        }
        self.choices.pop();
        for (local, taken) in after_taken {
            let skipped = self.locals.get(&local).cloned().unwrap_or_default();
            self.write(local, taken.or(skipped));
        }
        taken.or(skipped).under(read)
    }

    /// The loop of `body`, run while `condition` holds, whose trips depend on `range`: walked until what its locals depend on settles.
    /// Its value is what a `break` gives.
    fn looped(&mut self, range: Option<String>, condition: Option<LoweredExpr>, body: &[LoweredStmt]) -> ProbeReads {
        self.exits.push(None);
        let mut decided = range;
        loop {
            self.choices.push(decided.clone());
            self.written.push(BTreeMap::new());
            let tested = condition.and_then(|condition| self.value(condition).any());
            self.run(body);
            let written = self.close();
            self.choices.pop();
            let next = decided.clone().or(tested).or(self.exits.last().cloned().flatten());
            let mut settled = next.is_some() == decided.is_some();
            for (local, before) in written {
                let before = before.unwrap_or_default();
                let after = before.clone().or(self.locals.get(&local).cloned().unwrap_or_default());
                settled &= after == before;
                self.write(local, after);
            }
            decided = next;
            if settled {
                break;
            }
        }
        self.exits.pop();
        ProbeReads::of(decided)
    }

    /// An exit that gives a value of `given` and leaves the innermost `loops` loops, or the trip of one, where the choices around it lead to it.
    fn leave(&mut self, given: Option<String>, loops: usize) -> ProbeReads {
        let read = given.or(self.choices.iter().flatten().next().cloned());
        for exit in self.exits.iter_mut().rev().take(loops) {
            *exit = exit.take().or(read.clone());
        }
        ProbeReads::default()
    }
}
