//! [`Demand`]: which constant values the code that is not constant reads, and so are worth storing, and which constant statements
//! that code still needs. A value is stored where the largest constant expression stands, when computing it, following its
//! `let`s, is more than one operation; a cheaper one stays where it is, with the `let`s it reads.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Body, Expression, ExpressionId, Ir, StatementId};

use super::StorableType;
use super::constancy::Constancy;

/// A place in the source order of a body: the path of indices from the block down, an outer one before those under it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct SourcePosition(Vec<u32>);

impl SourcePosition {
    /// The first place under this one.
    fn inside(&self) -> SourcePosition {
        SourcePosition(self.0.iter().copied().chain([0]).collect())
    }

    /// This place, which moves on to the next beside it.
    fn advance(&mut self) -> SourcePosition {
        let here = self.clone();
        if let Some(last) = self.0.last_mut() {
            *last += 1;
        }
        here
    }
}

/// A constant value the functions read.
#[derive(Clone, Debug)]
pub(super) struct DemandedItem {
    /// The expression that first reads it.
    pub(super) expression: ExpressionId,
    /// How many bytes it has.
    pub(super) width: u32,
    /// Where it is first read.
    pub(super) position: SourcePosition,
}

/// The value a place names: a local, as its first `writes` writers left it, and a path of fields in it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PlaceValue {
    local: u32,
    writes: usize,
    path: Vec<u32>,
}

/// What the functions of a body read of its constant code.
#[derive(Debug, Default)]
pub(super) struct Demand {
    /// The values read, in source order.
    pub(super) items: Vec<DemandedItem>,
    /// The item each expression reads.
    pub(super) expressions: BTreeMap<ExpressionId, u32>,
    /// Where each statement that runs where it stands is.
    positions: BTreeMap<StatementId, SourcePosition>,
    /// The constant statements among them.
    constant: BTreeSet<StatementId>,
    /// The constant statements the functions still run.
    kept: BTreeSet<StatementId>,
}

impl Demand {
    /// What the functions of `body` read of what `constancy` finds constant.
    pub(super) fn of(body: Body<'_>, constancy: &Constancy<'_>) -> Demand {
        let mut walk = DemandWalk { ir: body.ir(), constancy, demand: Demand::default(), places: BTreeMap::new(), efforts: BTreeMap::new(), here: SourcePosition(vec![0]), read: Vec::new(), settled: BTreeSet::new() };
        walk.list(constancy.block());
        for input in constancy.inputs() {
            walk.input(*input);
        }
        walk.keep_what_is_read();
        walk.demand.sorted()
    }

    /// Where `statement` stands; the walk has met it, for a read stands under the statements that bind what it reads.
    pub(super) fn position(&self, statement: StatementId) -> &SourcePosition {
        &self.positions[&statement]
    }

    /// Whether `statement` runs before what stands at `position`. The walk goes in the order the code runs, so a statement it has
    /// not met yet does not.
    fn runs_before(&self, statement: StatementId, position: &SourcePosition) -> bool {
        self.positions.get(&statement).is_some_and(|at| at < position)
    }

    /// The constant statements the functions leave out.
    pub(super) fn omitted(&self) -> Vec<StatementId> {
        self.constant.difference(&self.kept).copied().collect()
    }

    /// This demand with its items in source order.
    fn sorted(mut self) -> Demand {
        let mut order: Vec<usize> = (0..self.items.len()).collect();
        order.sort_by(|first, second| self.items[*first].position.cmp(&self.items[*second].position));
        let mut rank = vec![0u32; order.len()];
        for (new, old) in (0u32..).zip(&order) {
            rank[*old] = new;
        }
        self.items = order.iter().map(|old| self.items[*old].clone()).collect();
        for index in self.expressions.values_mut() {
            *index = rank[*index as usize];
        }
        self
    }
}

/// Walks the code the functions run, collecting what it reads of the constant code.
struct DemandWalk<'c, 'ir> {
    ir: &'ir Ir,
    constancy: &'c Constancy<'ir>,
    demand: Demand,
    /// The item of each value a place names.
    places: BTreeMap<PlaceValue, u32>,
    /// The operations each expression costs, two standing for more than one.
    efforts: BTreeMap<ExpressionId, u32>,
    /// Where the walk is.
    here: SourcePosition,
    /// The locals read as they are and not yet looked at.
    read: Vec<u32>,
    /// The locals looked at.
    settled: BTreeSet<u32>,
}

impl<'c, 'ir> DemandWalk<'c, 'ir> {
    /// Walks the statements of a list: a constant one is noted, any other is run by the functions.
    fn list(&mut self, statements: &[StatementId]) {
        for statement in statements {
            let position = self.here.advance();
            self.demand.positions.insert(*statement, position);
            if self.constancy.is_constant_statement(*statement) {
                self.demand.constant.insert(*statement);
                continue;
            }
            for operand in self.ir.statement(*statement).operands() {
                self.expression(operand);
            }
        }
    }

    /// Walks `e`, evaluated where the block ends or before a statement of it. One that reads a local some statement writes is left as
    /// it is written: which value it reads is by where its function evaluates it.
    fn input(&mut self, e: ExpressionId) {
        let constancy = self.constancy;
        let free = &constancy.expression(e).free;
        if free.iter().any(|local| !constancy.writers(*local).is_empty()) {
            self.read.extend(free);
        } else {
            self.expression(e);
        }
    }

    /// Walks `e`: a constant value worth storing is an item, and anything else is evaluated by the functions, which read its locals.
    /// A closure is left as it is written, and so is an arm of a dispatch, which is one: a function value outlives the read of the
    /// pin.
    fn expression(&mut self, e: ExpressionId) {
        if self.item(e) {
            return;
        }
        let (ir, constancy) = (self.ir, self.constancy);
        let kind = ir.expression(e);
        match kind {
            Expression::Local(local) => self.read.push(*local),
            Expression::Closure { .. } => self.read.extend(&constancy.expression(e).free),
            Expression::Dispatch { value, arms } => {
                self.expression(*value);
                self.read.extend(arms.iter().flat_map(|arm| &constancy.expression(arm.body).free));
            }
            // the statements of a block run before its value, those of a loop after its bounds
            Expression::Block { statements, value } => {
                self.list(statements);
                if let Some(value) = value {
                    self.expression(*value);
                }
            }
            _ => {
                for operand in kind.operands() {
                    self.expression(operand);
                }
                self.list(kind.statements());
            }
        }
    }

    /// Whether `e` reads an item, a new one when no other expression reads its value.
    fn item(&mut self, e: ExpressionId) -> bool {
        if self.demand.expressions.contains_key(&e) {
            return true;
        }
        if !self.constancy.is_constant_value(e) {
            return false;
        }
        let Some(width) = StorableType::width(self.ir, self.ir.expression_type(e)) else { return false };
        if self.effort(e) < 2 {
            return false;
        }
        let position = self.here.advance();
        let place = self.place(e, &position);
        let index = match place.as_ref().and_then(|place| self.places.get(place)) {
            Some(index) => *index,
            None => {
                self.demand.items.push(DemandedItem { expression: e, width, position });
                self.demand.items.len() as u32 - 1
            }
        };
        self.places.extend(place.map(|place| (place, index)));
        self.demand.expressions.insert(e, index);
        true
    }

    /// The value the place `e` names when it is read at `position`; `None` for an expression that is no local nor a field of one.
    fn place(&self, e: ExpressionId, position: &SourcePosition) -> Option<PlaceValue> {
        let (mut at, mut path) = (e, Vec::new());
        loop {
            match self.ir.expression(at) {
                Expression::Field { expression, index } => {
                    path.push(*index);
                    at = *expression;
                }
                Expression::Local(local) => {
                    let writes = self.constancy.writers(*local).iter().filter(|writer| self.demand.runs_before(**writer, position)).count();
                    path.reverse();
                    return Some(PlaceValue { local: *local, writes, path });
                }
                _ => return None,
            }
        }
    }

    /// Keeps the definers of every constant local the functions read as it is. The value of a `let` is walked in its turn, so what is
    /// worth storing in it is; a local some statement writes is kept as it is written, with all it reads.
    fn keep_what_is_read(&mut self) {
        while let Some(local) = self.read.pop() {
            if !self.settled.insert(local) {
                continue;
            }
            let constancy = self.constancy;
            let definers = constancy.definers(local);
            self.demand.kept.extend(&definers);
            match definers.as_slice() {
                [binding] if constancy.statement(*binding).written.is_empty() => {
                    let named = PlaceValue { local, writes: 0, path: Vec::new() };
                    self.here = self.demand.position(*binding).inside();
                    for operand in self.ir.statement(*binding).operands() {
                        self.initial(operand, &named);
                    }
                }
                _ => self.read.extend(definers.iter().flat_map(|definer| constancy.statement(*definer).touched())),
            }
        }
    }

    /// Walks `e`, the value a `let` kept as it is binds to the local of `named`: the item that local is read from is the value of
    /// `e` too.
    fn initial(&mut self, e: ExpressionId, named: &PlaceValue) {
        match self.places.get(named) {
            Some(index) => {
                self.demand.expressions.insert(e, *index);
            }
            None => self.expression(e),
        }
    }

    /// The operations computing `e` costs, following the `let`s it reads: 0, 1, or 2 for more than one. A call, a loop, a math
    /// function, a method and a table are more than one; a literal, a param, a field and the making of a composite are none.
    fn effort(&mut self, e: ExpressionId) -> u32 {
        if let Some(effort) = self.efforts.get(&e) {
            return *effort;
        }
        let ir = self.ir;
        let kind = ir.expression(e);
        let own = match kind {
            Expression::Local(local) => return self.local_effort(*local),
            Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) | Expression::Default(_) | Expression::Param(_) | Expression::Environment(_) | Expression::SessionParameter { .. } => 0,
            Expression::Field { .. } | Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Length(_) | Expression::Cast { .. } => 0,
            Expression::Block { statements, .. } if statements.is_empty() => 0,
            Expression::Unary { .. } | Expression::Binary { .. } | Expression::Same { .. } | Expression::LevelCast { .. } | Expression::If { .. } | Expression::Index { .. } | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::Unwrap { .. } => 1,
            _ => 2,
        };
        let mut effort: u32 = own;
        for operand in kind.operands() {
            if effort >= 2 {
                break;
            }
            effort = (effort + self.effort(operand)).min(2);
        }
        self.efforts.insert(e, effort);
        effort
    }

    /// The operations the value of `local` costs: those of its `let`, and more than one when a statement writes it.
    fn local_effort(&mut self, local: u32) -> u32 {
        match self.constancy.definers(local).as_slice() {
            [binding] => self.ir.statement(*binding).operands().into_iter().map(|operand| self.effort(operand)).sum::<u32>().min(2),
            [] => 0,
            _ => 2,
        }
    }
}
