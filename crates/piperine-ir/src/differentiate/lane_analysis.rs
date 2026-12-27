//! The first half of the written partials: what each local, each part of a composite and each result depends on, found as
//! a fixed point over the code before a statement is written ([`LaneAnalysis`]). It writes nothing.
//!
//! The dependence of a local is the union over every value given to it anywhere in its code, whatever the order. The code is
//! walked again, the body and each function a moving call reaches, until no walk adds a lane: loops, branches and recursion
//! need no rule of their own.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::build::IrBuilder;
use crate::ids::{ExpressionId, FunctionId, StatementId};
use crate::model::{BinaryOp, Expression, IrOrigin, Operator, Place, Projection, QuantityRole, Statement, Terminal, UnaryOp, ValueMethod, ValueType};

use super::dependence::{LaneDependence, LanePattern, Lanes};
use super::shape::TangentShape;
use super::{Differentiation, NotDifferentiable, ReadColumn};

/// A function and what its arguments depend on: one function of the written partials.
pub(crate) type LaneKey = (FunctionId, Vec<LaneDependence>);

/// What one piece of code depends on: the body, or a function for one pattern of arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Unit {
    /// The reads that are lanes, lane `n` the `n`th; none in a function, which reads no probe.
    pub(crate) columns: Vec<ReadColumn>,
    /// What each local holds depends on.
    pub(crate) locals: Vec<LaneDependence>,
    /// What the function returns depends on.
    pub(crate) result: LaneDependence,
}

/// The dependences of a body and of every function it calls with a moving argument.
#[derive(Debug, Default)]
pub(crate) struct LaneAnalysis {
    /// The body.
    pub(crate) body: Unit,
    /// Each function, for each pattern of its arguments.
    pub(crate) functions: BTreeMap<LaneKey, Unit>,
    /// The first form met that no written partial covers.
    pub(crate) refused: Option<NotDifferentiable>,
    /// The most lanes of a call whose function is written with its tangents; a wider one is evaluated by dual numbers.
    pub(crate) widest_written_call: usize,
}

impl LaneAnalysis {
    /// The dependences of `statements`, then `roots`, over `locals` locals, by the reads `columns`.
    pub(crate) fn of(builder: &IrBuilder, locals: usize, statements: &[StatementId], roots: &[ExpressionId], columns: &[ReadColumn]) -> Self {
        let mut analysis = LaneAnalysis { body: Unit { columns: columns.to_vec(), locals: vec![LaneDependence::Still; locals], result: LaneDependence::Still }, functions: BTreeMap::new(), refused: None, widest_written_call: usize::MAX };
        loop {
            let mut unit = std::mem::take(&mut analysis.body);
            let mut walk = UnitWalk::of(builder, &mut analysis, &mut unit);
            for statement in statements {
                walk.statement(*statement);
            }
            for root in roots {
                walk.expression(*root);
            }
            let mut changed = walk.changed;
            analysis.body = unit;
            for key in analysis.functions.keys().cloned().collect::<Vec<_>>() {
                changed |= analysis.walk_function(builder, &key);
            }
            if !changed {
                return analysis;
            }
        }
    }

    /// How many pairs of a local of a function and a lane it moves with there are, over every function and pattern: what
    /// writing the functions out costs.
    pub(crate) fn function_pairs(&self) -> usize {
        self.functions.values().flat_map(|unit| &unit.locals).map(|held| held.lanes().iter().count()).sum()
    }

    /// How many pairs of a sum of contributions and a lane it moves with `statements` hold, those nested in them too.
    pub(crate) fn sum_tangents(&mut self, builder: &IrBuilder, statements: &[StatementId]) -> usize {
        let mut sums: Vec<(u32, QuantityRole, Operator, Lanes)> = Vec::new();
        let mut open_statements = statements.to_vec();
        let mut open_expressions = Vec::new();
        let mut met = BTreeSet::new();
        let mut unit = std::mem::take(&mut self.body);
        // the dependences are found, so each expression is walked once
        let mut known = HashMap::new();
        loop {
            if let Some(statement) = open_statements.pop().and_then(|id| builder.statement_kind(id)) {
                if let Statement::Contribute { branch, quantity, addends } = statement {
                    for addend in addends {
                        let mut walk = UnitWalk::of(builder, self, &mut unit);
                        walk.known = Some(&mut known);
                        let lanes = walk.expression(addend.value).lanes();
                        match sums.iter_mut().find(|(b, q, o, _)| (b, q, o) == (branch, quantity, &addend.operator)) {
                            Some((_, _, _, held)) => held.add(&lanes),
                            None => sums.push((*branch, *quantity, addend.operator, lanes)),
                        }
                    }
                }
                open_expressions.extend(statement.operands());
            } else if let Some(at) = open_expressions.pop() {
                if met.insert(at)
                    && let Some(kind) = builder.expression_kind(at)
                {
                    open_statements.extend_from_slice(kind.statements());
                    open_expressions.extend(kind.operands());
                }
            } else {
                self.body = unit;
                return sums.iter().map(|(_, _, _, lanes)| lanes.iter().count()).sum();
            }
        }
    }

    /// One walk of the function of `key`; whether it added a lane or a function.
    fn walk_function(&mut self, builder: &IrBuilder, key: &LaneKey) -> bool {
        let Some(data) = builder.function_data(key.0) else { return false };
        let Some(held) = self.functions.get_mut(key) else { return false };
        // the locals are walked out of the table; the result stays, which a call of the function by itself reads
        let mut unit = Unit { columns: Vec::new(), locals: std::mem::take(&mut held.locals), result: held.result.clone() };
        let mut walk = UnitWalk::of(builder, self, &mut unit);
        let value = walk.expression(data.body);
        walk.returns(&value);
        let changed = walk.changed;
        self.functions.insert(key.clone(), unit);
        changed
    }

    /// What the call of `function` with the pattern `pattern` returns, in the caller's lanes; a function not met before is
    /// noted and returns nothing yet, which `found` says.
    fn call(&mut self, builder: &IrBuilder, function: FunctionId, pattern: LanePattern, changed: &mut bool) -> LaneDependence {
        let key = (function, pattern.arguments);
        if let Some(unit) = self.functions.get(&key) {
            return unit.result.renamed(&|lane| pattern.callers.get(lane as usize).copied().unwrap_or(lane));
        }
        let Some(data) = builder.function_data(function) else { return LaneDependence::Still };
        let mut locals = vec![LaneDependence::Still; data.locals.len()];
        for (local, argument) in locals.iter_mut().zip(&key.1) {
            *local = argument.clone();
        }
        self.functions.insert(key, Unit { columns: Vec::new(), locals, result: LaneDependence::Still });
        *changed = true;
        LaneDependence::Still
    }
}

/// One walk of the code of one unit.
pub(crate) struct UnitWalk<'w> {
    /// The builder of the code.
    pub(crate) builder: &'w IrBuilder,
    /// The dependences of the other units.
    pub(crate) analysis: &'w mut LaneAnalysis,
    /// The unit walked.
    pub(crate) unit: &'w mut Unit,
    /// What each loop around the code being walked breaks with, innermost last.
    pub(crate) loops: Vec<LaneDependence>,
    /// How many `break`s the walk passed.
    pub(crate) breaks: usize,
    /// Whether the walk added a lane or met a function not met before.
    pub(crate) changed: bool,
    /// What each expression walked was found to depend on, kept where the dependences no longer change.
    pub(crate) known: Option<&'w mut HashMap<ExpressionId, LaneDependence>>,
}

impl<'w> UnitWalk<'w> {
    /// A walk of `unit`.
    pub(crate) fn of(builder: &'w IrBuilder, analysis: &'w mut LaneAnalysis, unit: &'w mut Unit) -> Self {
        UnitWalk { builder, analysis, unit, loops: Vec::new(), breaks: 0, changed: false, known: None }
    }

    /// Adds `value` to what the function returns depends on.
    fn returns(&mut self, value: &LaneDependence) {
        self.changed |= self.unit.result.join_at(&[], value);
    }

    /// Walks `statement`.
    pub(crate) fn statement(&mut self, statement: StatementId) {
        let Some(data) = self.builder.statement_kind(statement) else { return };
        match data {
            Statement::Let { local, initial_value } => {
                let value = self.expression(*initial_value);
                self.give(*local, &[], &value);
            }
            Statement::Assign { place, value, .. } => {
                let value = self.expression(*value);
                for index in place.index_operands().collect::<Vec<_>>() {
                    self.expression(index);
                }
                self.give(place.local, &Self::steps(place), &value);
            }
            other => {
                for operand in other.operands() {
                    self.expression(operand);
                }
            }
        }
    }

    /// The path of `place` as a dependence follows it.
    pub(crate) fn steps(place: &Place) -> Vec<Option<u32>> {
        place.path.iter().map(|step| match step {
            Projection::Field(field) => Some(*field),
            Projection::Index(_) => None,
        }).collect()
    }

    /// Adds `value` to what the part `path` of `local` depends on.
    fn give(&mut self, local: u32, path: &[Option<u32>], value: &LaneDependence) {
        if let Some(held) = self.unit.locals.get_mut(local as usize) {
            self.changed |= held.join_at(path, value);
        }
    }

    /// The dependence on the reads among the columns that `wanted` says the leaf is.
    fn read(&self, wanted: impl Fn(ReadColumn) -> bool) -> LaneDependence {
        LaneDependence::whole(self.unit.columns.iter().enumerate().filter(|(_, column)| wanted(**column)).map(|(lane, _)| lane as u32).collect())
    }

    /// Walks `expression` and says what its value depends on; a value with no float part depends on nothing.
    pub(crate) fn expression(&mut self, expression: ExpressionId) -> LaneDependence {
        if let Some(known) = self.known.as_ref().and_then(|known| known.get(&expression)) {
            return known.clone();
        }
        let breaks = self.breaks;
        let value = self.walked(expression);
        // what holds a `break` gives its value to the loop around it, so it is walked each time
        if let Some(known) = self.known.as_mut().filter(|_| breaks == self.breaks) {
            known.insert(expression, value.clone());
        }
        value
    }

    /// What [`Self::expression`] finds by walking.
    fn walked(&mut self, expression: ExpressionId) -> LaneDependence {
        let Some(data) = self.builder.expression_data(expression) else { return LaneDependence::Still };
        let value = self.form(&data.kind, &data.value_type);
        if !TangentShape::carries(self.builder, &data.value_type) {
            return LaneDependence::Still;
        }
        if matches!(data.kind, Expression::CallValue { .. } | Expression::Dispatch { .. }) && !value.is_still() {
            self.refuse(Differentiation::FUNCTION_VALUE_IN_A_PARTIAL, &data.origin);
        }
        value
    }

    /// Notes that `form`, at `origin`, has no written partial, unless one is noted already.
    fn refuse(&mut self, form: &'static str, origin: &IrOrigin) {
        self.analysis.refused.get_or_insert_with(|| NotDifferentiable { form, origin: origin.clone(), pass: None });
    }

    /// The union of what `operands` depend on.
    fn union(&mut self, operands: &[ExpressionId]) -> LaneDependence {
        let mut lanes = Lanes::default();
        for operand in operands {
            lanes.add(&self.expression(*operand).lanes());
        }
        LaneDependence::whole(lanes)
    }

    /// Walks the form `kind` of type `value_type`.
    fn form(&mut self, kind: &Expression, value_type: &ValueType) -> LaneDependence {
        match kind {
            Expression::Local(local) => self.unit.locals.get(*local as usize).cloned().unwrap_or_default(),
            Expression::Probe { plus, minus } => self.read(|column| [plus, minus].iter().any(|end| matches!(end, Terminal::Node(node) if column == ReadColumn::Node(*node)))),
            Expression::Flow { branch } => self.read(|column| column == ReadColumn::Flow(*branch)),
            Expression::History(site) => self.read(|column| column == ReadColumn::History(*site)),
            Expression::Noise(source) => self.read(|column| column == ReadColumn::Noise(*source)),
            Expression::Stimulus { site, .. } => {
                self.union(&kind.operands());
                self.read(|column| column == ReadColumn::Stimulus(*site))
            }
            Expression::Limit { site, .. } => {
                self.union(&kind.operands());
                self.read(|column| column == ReadColumn::Limit(*site))
            }
            Expression::Unary { operator: UnaryOp::Neg, expression } => self.expression(*expression),
            Expression::Binary { operator: BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Rem, left, right } => self.union(&[*left, *right]),
            Expression::Method { method, receiver, arguments } => self.method(*method, *receiver, arguments),
            Expression::Cast { expression, .. } => self.expression(*expression),
            Expression::Table { abscissa, .. } => self.expression(*abscissa),
            Expression::Tuple(parts) | Expression::StructOf { fields: parts, .. } => LaneDependence::Parts(parts.iter().map(|part| self.expression(*part)).collect()),
            Expression::Array(parts) | Expression::VariantOf { fields: parts, .. } => self.union(parts),
            Expression::ArrayRepeat { element, .. } => self.union(&[*element]),
            Expression::Field { expression, index } => self.expression(*expression).part(*index),
            Expression::Index { expression, index } => {
                self.expression(*index);
                self.union(&[*expression])
            }
            Expression::VariantField { expression, .. } | Expression::Unwrap { expression, .. } => self.union(&[*expression]),
            Expression::Block { .. } | Expression::If { .. } | Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Break(_) | Expression::Return(_) => self.control(kind),
            Expression::Call { function, arguments } => self.call(*function, arguments, value_type),
            // a function value depends on what the code under it reads: a call of one that moves is refused where written
            Expression::Closure { body, .. } => self.union(&[*body]),
            Expression::CallValue { .. } | Expression::Dispatch { .. } => self.union(&kind.operands()),
            // every other form is a constant of the run; what stands under it is walked for its statements
            _ => {
                self.union(&kind.operands());
                LaneDependence::Still
            }
        }
    }

    /// Walks the control form `kind`.
    fn control(&mut self, kind: &Expression) -> LaneDependence {
        match kind {
            Expression::Block { statements, value } => {
                for statement in statements {
                    self.statement(*statement);
                }
                value.map(|value| self.expression(value)).unwrap_or_default()
            }
            Expression::If { condition, then, otherwise } => {
                self.expression(*condition);
                let mut value = self.expression(*then);
                value.join(&self.expression(*otherwise));
                value
            }
            Expression::Loop { body } => self.looped(body),
            Expression::While { condition, body } => {
                self.expression(*condition);
                self.looped(body)
            }
            Expression::ForRange { low, high, body, .. } => {
                self.expression(*low);
                self.expression(*high);
                self.looped(body)
            }
            Expression::Break(value) => {
                self.breaks += 1;
                if let Some(value) = value {
                    let value = self.expression(*value);
                    if let Some(broken) = self.loops.last_mut() {
                        broken.join(&value);
                    }
                }
                LaneDependence::Still
            }
            Expression::Return(value) => {
                if let Some(value) = value {
                    let value = self.expression(*value);
                    self.returns(&value);
                }
                LaneDependence::Still
            }
            _ => LaneDependence::Still,
        }
    }

    /// What a method answers depends on.
    fn method(&mut self, method: ValueMethod, receiver: ExpressionId, arguments: &[ExpressionId]) -> LaneDependence {
        let operands: Vec<ExpressionId> = std::iter::once(receiver).chain(arguments.iter().copied()).collect();
        let every = self.union(&operands);
        match method {
            ValueMethod::Floor | ValueMethod::Ceil | ValueMethod::Round | ValueMethod::Trunc | ValueMethod::Signum | ValueMethod::DivEuclid => LaneDependence::Still,
            // the sign taken has no slope
            ValueMethod::Copysign => LaneDependence::whole(self.expression(receiver).lanes()),
            _ => every,
        }
    }

    /// Walks the body of a loop and says what its `break`s give.
    fn looped(&mut self, body: &[StatementId]) -> LaneDependence {
        self.loops.push(LaneDependence::Still);
        for statement in body {
            self.statement(*statement);
        }
        self.loops.pop().unwrap_or_default()
    }

    /// What `function(arguments)` returns.
    fn call(&mut self, function: FunctionId, arguments: &[ExpressionId], value_type: &ValueType) -> LaneDependence {
        let dependences: Vec<LaneDependence> = arguments.iter().map(|argument| self.expression(*argument)).collect();
        let pattern = LanePattern::of(&dependences);
        if pattern.is_still() || !TangentShape::carries(self.builder, value_type) {
            return LaneDependence::Still;
        }
        let takes_a_function = self.builder.function_data(function).is_some_and(|data| data.params.iter().any(|param| TangentShape::holds_function(self.builder, &param.value_type)));
        if takes_a_function {
            let origin = self.builder.expression_origin(arguments[0]).cloned().unwrap_or_else(Differentiation::no_origin);
            self.refuse(Differentiation::FUNCTION_VALUE_IN_A_PARTIAL, &origin);
            return LaneDependence::whole(pattern.callers.into_iter().collect());
        }
        self.analysis.call(self.builder, function, pattern, &mut self.changed)
    }
}
