//! [`Demand`]: which constant values the code that is not constant reads, and so are worth storing, and which constant statements
//! that code still needs. A value is stored where the largest constant expression stands, when computing it, following its
//! `let`s, is more than one operation; a cheaper one stays where it is, with the `let`s it reads.
//!
//! Code computed ahead must not run what its place would not have run, but for straight-line code of a bounded length
//! ([`CodeLength`]), which costs nothing worth a rule. The walk therefore knows how each piece of code comes to run
//! ([`Standing`]). Where constant tests alone decide, the step carries them ([`StepConditions`]). Where anything else does (a
//! test that is not constant, the body of a loop the functions run, a `return` or a fault of code before it that they run), code
//! that may run long is left to the functions ([`Demand::left`]).

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{BinaryOp, Body, Expression, ExpressionId, Ir, Statement, StatementId};

use super::{PreparedCode, StorableType};
use super::constancy::Constancy;
use super::equal_values::EqualValues;
use super::integer_ranges::IntegerRanges;
use super::length::CodeLength;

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

/// How one step of the computation runs.
#[derive(Clone, Debug, Default)]
pub(super) struct StepConditions {
    /// Whether it can fault out of its place.
    pub(super) faults: bool,
    /// Whether it may run long.
    pub(super) long: bool,
    /// Whether its fault is one of its place: no code after it runs.
    pub(super) stops: bool,
    /// The constant tests it stands under: the item of each, with the outcome under which the step runs.
    pub(super) tests: Vec<(u32, bool)>,
}

/// A constant test some code stands under.
#[derive(Clone, Debug)]
struct StandingTest {
    /// The test.
    expression: ExpressionId,
    /// The first expression written as the test is, the test where its form does not tell.
    first: ExpressionId,
    /// The outcome under which the code runs.
    outcome: bool,
    /// Where the test is made.
    position: SourcePosition,
}

/// How the place of a piece of code comes to run.
#[derive(Clone, Debug, Default)]
struct Standing {
    /// The constant tests around it, the outermost first.
    tests: Vec<StandingTest>,
    /// Whether something that is not constant decides too.
    varying: bool,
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
    /// How the step that computes it runs.
    pub(super) conditions: StepConditions,
}

/// The value a place names: a local, as its first `writes` writers left it, and a path of fields in it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PlaceValue {
    local: u32,
    writes: usize,
    path: Vec<u32>,
}

/// A `let` written as one before it is: its local holds the value of the other's.
#[derive(Clone, Copy, Debug)]
pub(super) struct SameLet {
    /// The local it binds.
    local: u32,
    /// The local of the other.
    pub(super) value: u32,
    /// The other `let`.
    computed: StatementId,
}

impl SameLet {
    /// The step that binds its local.
    pub(super) fn code(self) -> PreparedCode {
        PreparedCode::Same { local: self.local, value: self.value }
    }
}

/// A value computed ahead, and where: code under the same constant tests may read it.
#[derive(Clone, Debug)]
struct ComputedValue<T> {
    /// The constant tests around the code that asked for it.
    tests: Vec<StandingTest>,
    /// What holds it.
    holder: T,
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
    /// The constant statements among them, each with how the step that runs it runs.
    constant: BTreeMap<StatementId, StepConditions>,
    /// The constant `let`s among them written as another.
    same: BTreeMap<StatementId, SameLet>,
    /// The constant statements the functions still run.
    kept: BTreeSet<StatementId>,
    /// The statements that read constants alone and may run long where a constant does not decide whether they run: the
    /// functions run them, so nothing they give is constant.
    left: Vec<StatementId>,
}

impl Demand {
    /// What the functions of `body` read of what `constancy` finds constant.
    pub(super) fn of<'ir>(body: Body<'ir>, constancy: &Constancy<'ir>) -> Demand {
        let mut walk = DemandWalk::new(body, constancy);
        let (analog, observation) = constancy.block().split_at(body.analog().map_or(0, <[StatementId]>::len));
        walk.list(analog);
        // which function evaluates an observation or an input, and when, is no matter of the block
        walk.standing.varying = true;
        walk.list(observation);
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

    /// The statements to be taken for code that is not constant (`Constancy::leave`), after which the demand is another.
    pub(super) fn left(&self) -> &[StatementId] {
        &self.left
    }

    /// The `let` that `statement` is written as, if it is one written as another.
    pub(super) fn same(&self, statement: StatementId) -> Option<SameLet> {
        self.same.get(&statement).copied()
    }

    /// The statement whose step computes what `statement` gives: itself, or the `let` it is written as.
    pub(super) fn computed_by(&self, statement: StatementId) -> StatementId {
        self.same(statement).map_or(statement, |same| same.computed)
    }

    /// The constant statements the functions leave out.
    pub(super) fn omitted(&self) -> Vec<StatementId> {
        self.constant().filter(|statement| !self.kept.contains(statement)).collect()
    }

    /// The constant statements.
    fn constant(&self) -> impl Iterator<Item = StatementId> {
        self.constant.keys().copied()
    }

    /// The constant statements whose fault the computation must know: those left out, whose fault is raised where they stood, and
    /// those the functions keep before a step that may run long, which then does not run. The fault of a `let` whose value is an
    /// item is the item's.
    pub(super) fn faulting(&self, ir: &Ir) -> BTreeSet<StatementId> {
        let long = self.constant.iter().filter(|(_, conditions)| conditions.long).map(|(statement, _)| self.position(*statement));
        let last = long.chain(self.items.iter().filter(|item| item.conditions.long).map(|item| &item.position)).max();
        let is_item = |statement: StatementId| matches!(ir.statement(statement), Statement::Let { initial_value, .. } if self.expressions.contains_key(initial_value));
        let is_known = |statement: StatementId| !self.kept.contains(&statement) || (last.is_some_and(|last| self.position(statement) < last) && !is_item(statement));
        self.constant().filter(|statement| ir.statement_can_fault(*statement) && is_known(*statement)).map(|statement| self.computed_by(statement)).collect()
    }

    /// How the step that runs the constant `statement` runs.
    pub(super) fn conditions(&self, statement: StatementId) -> &StepConditions {
        &self.constant[&statement]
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
        let items = self.items.iter_mut().map(|item| &mut item.conditions);
        for (test, _) in items.chain(self.constant.values_mut()).flat_map(|conditions| &mut conditions.tests) {
            *test = rank[*test as usize];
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
    /// Whether a block of each expression looked at binds a costly value.
    binding: BTreeMap<ExpressionId, bool>,
    /// Where the walk is.
    here: SourcePosition,
    /// The locals read as they are and not yet looked at.
    read: Vec<u32>,
    /// The locals looked at.
    settled: BTreeSet<u32>,
    /// How long code may run.
    lengths: CodeLength<'ir>,
    /// Which constants are written alike.
    equal: EqualValues<'c, 'ir>,
    /// Between which bounds the integers lie.
    ranges: IntegerRanges<'ir>,
    /// The items of each value, by the first expression written so.
    stored: BTreeMap<ExpressionId, Vec<ComputedValue<u32>>>,
    /// The constant `let`s of each value, by the first expression written so.
    bound: BTreeMap<ExpressionId, Vec<ComputedValue<(StatementId, u32)>>>,
    /// How the code the walk is at comes to run.
    standing: Standing,
    /// How each constant statement comes to run.
    standings: BTreeMap<StatementId, Standing>,
    /// Whether code before the walk may have ended the run of the block, or left it, for a reason no step knows.
    unsure: bool,
}

impl<'c, 'ir> DemandWalk<'c, 'ir> {
    /// The passes a loop of literal bounds may have and still be sure to end: under the bound of a loop (§1 rule 11).
    const FEW_PASSES: i128 = 1 << 24;
    /// The bytes of a `bool`.
    const TEST_WIDTH: u32 = 1;

    /// A walk at the start of the block.
    fn new(body: Body<'ir>, constancy: &'c Constancy<'ir>) -> Self {
        let ir = body.ir();
        DemandWalk {
            ir,
            constancy,
            demand: Demand::default(),
            places: BTreeMap::new(),
            efforts: BTreeMap::new(),
            binding: BTreeMap::new(),
            here: SourcePosition(vec![0]),
            read: Vec::new(),
            settled: BTreeSet::new(),
            lengths: CodeLength::new(ir),
            equal: EqualValues::new(ir, constancy),
            ranges: IntegerRanges::new(ir, body.locals()),
            stored: BTreeMap::new(),
            bound: BTreeMap::new(),
            standing: Standing::default(),
            standings: BTreeMap::new(),
            unsure: false,
        }
    }

    /// Whether constant tests alone, and faults of steps, decide that the code here runs.
    fn is_sure(&self) -> bool {
        !self.standing.varying && !self.unsure
    }

    /// Walks the statements of a list: a constant one is noted, any other is run by the functions.
    fn list(&mut self, statements: &[StatementId]) {
        for statement in statements {
            let position = self.here.advance();
            self.demand.positions.insert(*statement, position);
            self.ranges.note(*statement);
            if self.is_same_let(*statement) {
                continue;
            }
            if self.constancy.is_constant_statement(*statement) {
                let long = self.lengths.is_long_statement(*statement);
                if !long || self.is_sure() {
                    self.standings.insert(*statement, Standing { varying: !self.is_sure(), ..self.standing.clone() });
                    let conditions = self.conditions(self.ir.moved_statement_can_fault(*statement), long);
                    self.demand.constant.insert(*statement, conditions);
                    self.note_let(*statement);
                    continue;
                }
                // one that gives no local gives nothing to take back
                let reach = self.constancy.statement(*statement);
                if reach.binds.is_some() || !reach.written.is_empty() {
                    self.demand.left.push(*statement);
                }
            }
            let kind = self.ir.statement(*statement);
            if matches!(kind, Statement::BoundStep { .. }) {
                self.beside(&kind.operands());
                continue;
            }
            for operand in kind.operands() {
                self.expression(operand);
            }
            self.unsure |= self.write_can_fault(*statement);
        }
    }

    /// The local and the value of `statement`, a constant `let` whose local no statement writes and whose value costs more than one
    /// operation; with the first expression written as its value is.
    fn costly_let(&mut self, statement: StatementId) -> Option<(u32, ExpressionId)> {
        let Statement::Let { local, initial_value } = self.ir.statement(statement) else { return None };
        if !self.constancy.is_constant_statement(statement) || self.equal.bound_value(*local).is_none() || self.effort(*initial_value) < 2 {
            return None;
        }
        self.equal.first(*initial_value).map(|first| (*local, first))
    }

    /// Notes what the constant `let` `statement` computes, for those written as it is.
    fn note_let(&mut self, statement: StatementId) {
        if let Some((local, first)) = self.costly_let(statement) {
            let tests = self.standing.tests.clone();
            self.bound.entry(first).or_default().push(ComputedValue { tests, holder: (statement, local) });
        }
    }

    /// Whether `statement` is a constant `let` written as one that was computed ahead wherever this one runs; it is then noted as
    /// that one's value, and runs nothing: how long the value takes was asked where it is computed.
    fn is_same_let(&mut self, statement: StatementId) -> bool {
        let Some((local, first)) = self.costly_let(statement) else { return false };
        let here = self.demand.position(statement);
        let computed = self.bound.get(&first).and_then(|lets| lets.iter().find(|value| self.stands_under(&value.tests) && self.demand.runs_before(value.holder.0, here)));
        let Some(ComputedValue { holder: (computed, value), .. }) = computed.cloned() else { return false };
        self.standings.insert(statement, Standing { varying: !self.is_sure(), ..self.standing.clone() });
        self.demand.constant.insert(statement, StepConditions::default());
        self.demand.same.insert(statement, SameLet { local, value, computed });
        true
    }

    /// Whether the code here stands under each of `tests` too, by the way they are written.
    fn stands_under(&self, tests: &[StandingTest]) -> bool {
        tests.iter().all(|test| self.standing.tests.iter().any(|around| around.outcome == test.outcome && around.first == test.first))
    }

    /// Whether the write `statement` makes can fault: not when every index of its place lies within its array and its operator raises
    /// nothing.
    fn write_can_fault(&self, statement: StatementId) -> bool {
        let raises = |operator: BinaryOp| matches!(operator, BinaryOp::Div | BinaryOp::Rem | BinaryOp::Shl | BinaryOp::Shr);
        match self.ir.statement(statement) {
            Statement::Assign { place, operator, .. } if !operator.is_some_and(raises) && self.ranges.holds_place(place) => false,
            _ => self.ir.write_can_fault(statement),
        }
    }

    /// Whether `e`, computed ahead, can fault: a part of a composite, named by its fields and by indices that lie within their arrays,
    /// faults as the composite does.
    fn moved_can_fault(&self, e: ExpressionId) -> bool {
        let mut at = e;
        loop {
            at = match self.ir.expression(at) {
                Expression::Field { expression, .. } => *expression,
                Expression::Index { expression, index } if self.ranges.within(*index, self.ir.expression_type(*expression)) => *expression,
                _ => return self.ir.moved_expression_can_fault(at),
            };
        }
    }

    /// How a step that stands here runs, one that can fault when `faults` and may run long when `long`. Straight-line code that
    /// cannot fault runs whatever the tests are.
    fn conditions(&mut self, faults: bool, long: bool) -> StepConditions {
        let sure = self.is_sure();
        self.unsure |= faults && !sure;
        let tests = if sure && (faults || long) { self.tests() } else { Vec::new() };
        StepConditions { faults, long, stops: faults && sure, tests }
    }

    /// The items of the tests around the walk, each stored for the steps under it to ask.
    fn tests(&mut self) -> Vec<(u32, bool)> {
        let mut found: Vec<(u32, bool)> = Vec::new();
        for test in self.standing.tests.clone() {
            let item = match self.demand.expressions.get(&test.expression) {
                Some(item) => *item,
                None => {
                    let faults = self.ir.moved_expression_can_fault(test.expression);
                    let tests = if faults { found.clone() } else { Vec::new() };
                    self.store(test.expression, Self::TEST_WIDTH, test.position, |_| StepConditions { faults, long: false, stops: faults, tests })
                }
            };
            found.push((item, test.outcome));
        }
        found
    }

    /// Walks `e`, which runs when `test`, made at `position`, is `outcome`.
    fn under(&mut self, test: ExpressionId, position: &SourcePosition, outcome: bool, e: ExpressionId) {
        let around = self.standing.clone();
        if self.constancy.is_constant_value(test) {
            let first = self.equal.first(test).unwrap_or(test);
            self.standing.tests.push(StandingTest { expression: test, first, outcome, position: position.clone() });
        } else {
            self.standing.varying = true;
        }
        self.expression(e);
        self.standing = around;
    }

    /// Walks `operands`, what the site of a `limit`, an `ac_stim` or a `bound_step` is given. A function of the site evaluates them
    /// and not the block: an `ac_stim` in a small-signal sweep alone, a step at an accepted solution, a limiter and its seed where
    /// the `limit` stands enabled and has no past. So no constant decides that they run, and a fault of theirs ends no run of the
    /// block.
    fn beside(&mut self, operands: &[ExpressionId]) {
        let (varying, unsure) = (std::mem::replace(&mut self.standing.varying, true), self.unsure);
        for operand in operands {
            self.expression(*operand);
        }
        (self.standing.varying, self.unsure) = (varying, unsure);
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
        self.parts(e);
        self.unsure |= self.may_end(e);
    }

    /// Walks what runs under `e`, which the functions evaluate, in the order it runs.
    fn parts(&mut self, e: ExpressionId) {
        let (ir, constancy) = (self.ir, self.constancy);
        let kind = ir.expression(e);
        match kind {
            Expression::Local(local) => self.read.push(*local),
            Expression::If { condition, then, otherwise } => {
                let position = self.here.advance();
                self.expression(*condition);
                self.under(*condition, &position, true, *then);
                self.under(*condition, &position, false, *otherwise);
            }
            Expression::Binary { operator: operator @ (BinaryOp::And | BinaryOp::Or), left, right } => {
                let position = self.here.advance();
                self.expression(*left);
                self.under(*left, &position, *operator == BinaryOp::And, *right);
            }
            Expression::Closure { .. } => self.read.extend(&constancy.expression(e).free),
            Expression::Dispatch { value, arms } => {
                self.expression(*value);
                self.read.extend(arms.iter().flat_map(|arm| &constancy.expression(arm.body).free));
            }
            Expression::Limit { .. } | Expression::Stimulus { .. } => self.beside(&kind.operands()),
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
                // a loop may run its body no time, or leave it anywhere
                self.ranges.note_loop(e);
                let around = self.standing.clone();
                self.standing.varying |= !kind.statements().is_empty();
                self.list(kind.statements());
                self.standing = around;
            }
        }
    }

    /// Whether the functions, once they have evaluated `e`, may not go on to the code after it: `e` can fault by itself, or returns. The
    /// field of a variant stands under its test, an index within its array reads an element, and a loop of a few passes ends.
    fn may_end(&self, e: ExpressionId) -> bool {
        let ir = self.ir;
        let kind = ir.expression(e);
        match kind {
            Expression::Return(_) => true,
            Expression::VariantField { .. } => false,
            Expression::ForRange { low, high, .. } => self.ranges.passes(*low, *high).is_none_or(|passes| passes > Self::FEW_PASSES),
            Expression::Index { expression, index } => !self.ranges.within(*index, ir.expression_type(*expression)),
            Expression::Call { .. } => ir.expression_can_fault(e),
            Expression::Dispatch { arms, .. } => arms.iter().any(|arm| ir.expression_can_fault(arm.body)),
            Expression::Binary { left, .. } => kind.can_fault_itself(ir.expression_type(e), Some(ir.expression_type(*left))),
            _ => kind.can_fault_itself(ir.expression_type(e), None),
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
        if let Some(index) = self.stored_item(e) {
            self.demand.expressions.insert(e, index);
            return true;
        }
        // one that binds a value of its own is walked into, so that the value is the one computed for it elsewhere (§1 rule 4)
        if self.binds_a_costly_value(e) {
            return false;
        }
        let long = self.lengths.is_long(e);
        if long && !self.is_sure() {
            return false;
        }
        let position = self.here.advance();
        self.store(e, width, position, |walk| walk.conditions(walk.moved_can_fault(e), long));
        true
    }

    /// Whether a block of `e` binds by a `let` a value that costs more than one operation: the value may be one other code reads
    /// too. A loop and a closure are not looked into: what they bind is computed as often as they run.
    fn binds_a_costly_value(&mut self, e: ExpressionId) -> bool {
        if let Some(binds) = self.binding.get(&e) {
            return *binds;
        }
        let kind = self.ir.expression(e);
        let binds = match kind {
            Expression::Closure { .. } | Expression::Dispatch { .. } | Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } => false,
            _ => {
                kind.statements().iter().any(|statement| self.costly_let(*statement).is_some())
                    || kind.operands().into_iter().any(|operand| self.binds_a_costly_value(operand))
            }
        };
        self.binding.insert(e, binds);
        binds
    }

    /// The item expression `e`, of `width` bytes, reads its value from, evaluated at `position`: the one of the place it names, else
    /// a new one that runs as `conditions` says. A read of a place runs nothing: how its value came to be is by the steps that gave
    /// it.
    fn store(&mut self, e: ExpressionId, width: u32, position: SourcePosition, conditions: impl FnOnce(&mut Self) -> StepConditions) -> u32 {
        let place = self.place(e, &position);
        let index = match place.as_ref().and_then(|place| self.places.get(place)) {
            Some(index) => *index,
            None => {
                let conditions = if place.is_some() { StepConditions::default() } else { conditions(self) };
                self.demand.items.push(DemandedItem { expression: e, width, position, conditions });
                self.demand.items.len() as u32 - 1
            }
        };
        self.places.extend(place.map(|place| (place, index)));
        if let Some(first) = self.equal.first(e) {
            let tests = self.standing.tests.clone();
            self.stored.entry(first).or_default().push(ComputedValue { tests, holder: index });
        }
        self.demand.expressions.insert(e, index);
        index
    }

    /// The item that holds the value of `e` already: one of an expression written as `e` is, computed wherever `e` is read.
    fn stored_item(&mut self, e: ExpressionId) -> Option<u32> {
        let first = self.equal.first(e)?;
        self.stored.get(&first)?.iter().find(|value| self.stands_under(&value.tests)).map(|value| value.holder)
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
    /// worth storing in it is; a local some statement writes is kept as it is written, with all it reads. A `let` left to the
    /// functions (`Demand::left`) has no standing here, though its local is constant until the demand is asked again.
    fn keep_what_is_read(&mut self) {
        while let Some(local) = self.read.pop() {
            if !self.settled.insert(local) {
                continue;
            }
            let constancy = self.constancy;
            let definers = constancy.definers(local);
            self.demand.kept.extend(&definers);
            match definers.as_slice() {
                [binding] if constancy.statement(*binding).written.is_empty() && self.standings.contains_key(binding) => {
                    let named = PlaceValue { local, writes: 0, path: Vec::new() };
                    self.here = self.demand.position(*binding).inside();
                    (self.standing, self.unsure) = (self.standings[binding].clone(), false);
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
            Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) | Expression::Param(_) | Expression::Environment(_) | Expression::SessionParameter { .. } => 0,
            Expression::Field { .. } | Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Length(_) | Expression::Cast { .. } => 0,
            Expression::Block { statements, .. } if statements.is_empty() => 0,
            Expression::Unary { .. } | Expression::Binary { .. } | Expression::LevelCast { .. } | Expression::If { .. } | Expression::Index { .. } | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::Unwrap { .. } => 1,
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
