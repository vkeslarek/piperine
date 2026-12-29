//! The second half of the written partials: the code written in one pass over a body or a function, every dependence known
//! before the first statement ([`PartialWriter`]). Each value statement is written once, followed by one tangent statement
//! for each lane its target depends on.
//!
//! An expression that depends on a lane, or holds a statement, is written in a flat form: each operand a leaf or a local, so
//! that a tangent reads an operand again without computing it again, and each tangent is the rule of [`DualRules`] over
//! those reads. Every other expression is copied as it is. The control flow of the written code is in `flow`.

mod flow;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::build::IrBuilder;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{BinaryOp, Expression, IrOrigin, Local, Place, Projection, Statement, ValueMethod, ValueType};

use super::dependence::LaneDependence;
use super::dual_rules::DualRules;
use super::functions::TangentLayout;
use super::lane_analysis::{LaneAnalysis, Unit, UnitWalk};
use super::partials::PartialCode;
use super::rules::TangentRules;
use super::shape::Tangent;
use super::statements::TangentFrame;
use super::{Differentiation, NotDifferentiable, ReadColumn, Variable};

/// The factors of the tangent of one operation, each bound once for its statement.
struct BoundSlopes {
    /// Each operand that may move, with the factor of its tangent.
    factors: Vec<(ExpressionId, ExpressionId)>,
    /// Whether a tangent that is 0 gives 0 whatever its factor, the rule of a function; a quotient multiplies it out.
    guarded: bool,
    /// The operand whose tangent is added as it is, the addend of `mul_add`.
    addend: Option<ExpressionId>,
}

/// A part of a body asked whether writing it again adds anything.
#[derive(Debug, Clone, Copy)]
enum Inert {
    /// A statement.
    Statement(StatementId),
    /// An expression.
    Expression(ExpressionId),
}

/// The writing of one unit: the body, or one function for one pattern of its arguments.
pub(super) struct PartialWriter<'b> {
    /// The builder, the locals of the code written and the statement list being written.
    pub(super) differentiation: Differentiation<'b>,
    /// The dependences of every unit.
    pub(super) analysis: LaneAnalysis,
    /// The dependences of this unit, by the locals of the source.
    pub(super) unit: Unit,
    /// Where each local of the source stands in the code written.
    pub(super) layout: TangentLayout,
    /// The tangent local of each local written, lane by lane.
    pub(super) slots: BTreeMap<u32, BTreeMap<u32, u32>>,
    /// The lanes the `break`s of each loop around the point give, innermost last.
    pub(super) loops: Vec<Vec<u32>>,
    /// The lanes of what the function being written returns, in the order of its pair.
    pub(super) returned: Vec<u32>,
    /// The roots whose partials are asked.
    asked: BTreeSet<ExpressionId>,
    /// The expression written for each root met.
    found: BTreeMap<ExpressionId, ExpressionId>,
    /// The tangent of each root met by each column.
    partials: BTreeMap<ExpressionId, Vec<(ReadColumn, ExpressionId)>>,
    /// What each expression of the source walked depends on: the analysis is done, so it holds for the whole writing.
    known: HashMap<ExpressionId, LaneDependence>,
    /// How many tangent statements were written.
    pub(super) tangent_statements: usize,
    /// The assignments of the source written with no tangent: they stay for the fault they can raise, and no root reads
    /// their local.
    pub(super) values_only: BTreeSet<StatementId>,
}

impl<'b> PartialWriter<'b> {
    /// The writer of the body over `locals`, the partials of `asked` wanted.
    pub(super) fn of_body(builder: &'b mut IrBuilder, analysis: LaneAnalysis, locals: Vec<Local>, asked: BTreeSet<ExpressionId>) -> Self {
        let unit = analysis.body.clone();
        let source = builder.expression_count();
        let mut writer = Self::of_unit(builder, analysis, unit, locals, TangentLayout::IN_PLACE);
        writer.differentiation.shared_below = source;
        writer.asked = asked;
        writer
    }

    /// The writer of `unit`, whose code has the locals `locals`, those of the source where `layout` puts them.
    pub(super) fn of_unit(builder: &'b mut IrBuilder, analysis: LaneAnalysis, unit: Unit, locals: Vec<Local>, layout: TangentLayout) -> Self {
        let nothing = builder.expression(Expression::Unit, ValueType::Unit, Differentiation::no_origin());
        let frame = TangentFrame::of_function(builder, locals, nothing);
        let variable = Variable::Read(ReadColumn::Noise(u32::MAX));
        let differentiation = Differentiation { builder, variable, frame: Some(frame), unwritable: None, signals: Default::default(), width: ValueType::F64, shared_below: 0 };
        PartialWriter { differentiation, analysis, unit, layout, slots: BTreeMap::new(), loops: Vec::new(), returned: Vec::new(), asked: BTreeSet::new(), found: BTreeMap::new(), partials: BTreeMap::new(), known: HashMap::new(), tangent_statements: 0, values_only: BTreeSet::new() }
    }

    /// Writes `statements`, then each root no statement holds.
    pub(super) fn write_block(mut self, statements: &[StatementId], observation: &[StatementId], roots: &[ExpressionId]) -> Result<PartialCode, NotDifferentiable> {
        for statement in statements {
            self.statement(*statement)?;
        }
        let observed = self.written_so_far();
        for statement in observation {
            self.statement(*statement)?;
        }
        let observation = observed..self.written_so_far();
        for root in roots {
            if !self.found.contains_key(root) {
                self.lower(*root)?;
            }
        }
        self.differentiation.written(Ok(()))?;
        let Some(frame) = self.differentiation.frame.take() else {
            return Err(NotDifferentiable { form: "a local outside a function", origin: Differentiation::no_origin(), pass: None });
        };
        Ok(PartialCode { statements: frame.written, locals: frame.locals, roots: self.found, partials: self.partials, tangent_statements: self.tangent_statements, observation, quiet: Vec::new() })
    }

    /// How many statements the list being written holds.
    fn written_so_far(&self) -> usize {
        self.differentiation.frame.as_ref().map_or(0, |frame| frame.written.len())
    }

    // ---- what is read of the source ------------------------------------------------

    /// What the value of `source` depends on.
    pub(super) fn depends(&mut self, source: ExpressionId) -> LaneDependence {
        let mut walk = UnitWalk::of(&*self.differentiation.builder, &mut self.analysis, &mut self.unit);
        walk.known = Some(&mut self.known);
        walk.expression(source)
    }

    /// Whether `source` holds what a copy would not write: a statement, a loop, an exit, a `limit` or a root.
    fn must_walk(&self, source: ExpressionId) -> bool {
        let builder = &*self.differentiation.builder;
        let mut open = vec![source];
        while let Some(at) = open.pop() {
            // a root that holds no other is read as it is, and noted by the one who lowers it
            if at != source && self.asked.contains(&at) {
                return true;
            }
            match builder.expression_kind(at) {
                // a block that writes no local of another and adds to no branch is one value: kept whole, what is known of
                // it by its id still holds
                Some(Expression::Block { statements, value }) => {
                    for statement in statements {
                        let Some(Statement::Let { initial_value: held, .. } | Statement::Expression(held)) = builder.statement_kind(*statement) else { return true };
                        open.push(*held);
                    }
                    open.extend(*value);
                }
                Some(Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) | Expression::Limit { .. }) => return true,
                Some(Expression::Closure { .. }) | None => {}
                Some(kind) => open.extend(kind.operands()),
            }
        }
        false
    }

    // ---- expressions ---------------------------------------------------------------

    /// Writes the statements `source` needs and gives the expression of its value, whose tangent the rules give.
    pub(super) fn lower(&mut self, source: ExpressionId) -> Result<ExpressionId, NotDifferentiable> {
        let dependence = self.depends(source);
        let still = dependence.is_still() && (!self.must_walk(source) || self.is_inert(Inert::Expression(source)));
        let value = if still { self.copied(source)? } else { self.form(source, &dependence)? };
        if self.asked.contains(&source) && !self.found.contains_key(&source) {
            return self.root(source, value, &dependence);
        }
        Ok(value)
    }

    /// `source`, which depends on no lane and holds no root, as the code written reads it: the source itself where the
    /// locals stand where they did, so that what is known of it by its id (a prepared value) still holds; else its copy.
    fn copied(&mut self, source: ExpressionId) -> Result<ExpressionId, NotDifferentiable> {
        if self.layout == TangentLayout::IN_PLACE { Ok(source) } else { self.differentiation.moved(source, self.layout) }
    }

    /// Whether writing `root` again would add nothing: it gives a tangent to no local, holds no root and no `limit`, and
    /// leaves no loop or function around it. Such a part of a body is kept as it is, so that what is known of it by its
    /// id (a statement whose value is prepared, which the functions leave out) still holds.
    fn is_inert(&self, root: Inert) -> bool {
        if self.layout != TangentLayout::IN_PLACE {
            return false;
        }
        let builder = &*self.differentiation.builder;
        let still = |local: u32| self.unit.locals.get(local as usize).is_none_or(LaneDependence::is_still);
        // each with the number of loops inside `root` around it
        let mut open = vec![(root, 0usize)];
        while let Some((at, loops)) = open.pop() {
            match at {
                Inert::Statement(statement) => {
                    let Some(kind) = builder.statement_kind(statement) else { return false };
                    match kind {
                        Statement::Contribute { .. } => return false,
                        Statement::Let { local, .. } if !still(*local) => return false,
                        Statement::Assign { place, .. } if !still(place.local) => return false,
                        _ => open.extend(kind.operands().into_iter().map(|operand| (Inert::Expression(operand), loops))),
                    }
                }
                Inert::Expression(expression) => {
                    if self.asked.contains(&expression) {
                        return false;
                    }
                    let Some(kind) = builder.expression_kind(expression) else { return false };
                    let inside = match kind {
                        Expression::Limit { .. } | Expression::Return(_) => return false,
                        Expression::Break(_) | Expression::Continue if loops == 0 => return false,
                        Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } => loops + 1,
                        _ => loops,
                    };
                    open.extend(kind.statements().iter().map(|statement| (Inert::Statement(*statement), inside)));
                    open.extend(kind.operands().into_iter().map(|operand| (Inert::Expression(operand), loops)));
                }
            }
        }
        true
    }

    /// Appends the statement `statement` of the source as it is.
    fn keep(&mut self, statement: StatementId, origin: &IrOrigin) -> Result<(), NotDifferentiable> {
        self.differentiation.keep(statement, origin)
    }

    /// Notes the root `source`, written as `value`, and its partials.
    fn root(&mut self, source: ExpressionId, value: ExpressionId, dependence: &LaneDependence) -> Result<ExpressionId, NotDifferentiable> {
        // a method's slope reads its value: bound, it is computed once
        let value = if matches!(self.differentiation.builder.expression_kind(value), Some(Expression::Method { .. })) { self.bind(value, dependence)? } else { value };
        self.found.insert(source, value);
        for lane in dependence.lanes() {
            if let (Some(column), Tangent::Of(tangent)) = (self.unit.columns.get(lane as usize).copied(), self.tangent(lane, value, None)?) {
                self.partials.entry(source).or_default().push((column, tangent));
            }
        }
        Ok(value)
    }

    /// The value of `source` as a leaf or the read of a local.
    pub(super) fn atom(&mut self, source: ExpressionId) -> Result<ExpressionId, NotDifferentiable> {
        let value = self.lower(source)?;
        if self.is_atom(value) {
            return Ok(value);
        }
        let dependence = self.depends(source);
        self.bind(value, &dependence)
    }

    /// Whether reading `value` again computes nothing: a local or a leaf.
    fn is_atom(&self, value: ExpressionId) -> bool {
        if self.differentiation.constant_exponent(value).is_some() {
            return true;
        }
        match self.differentiation.builder.expression_kind(value) {
            Some(Expression::Closure { .. } | Expression::FunctionRef(_)) => true,
            Some(Expression::Call { .. } | Expression::CallValue { .. } | Expression::Block { .. } | Expression::Loop { .. }) | None => false,
            Some(kind) => kind.operands().is_empty(),
        }
    }

    /// The values of `sources`, evaluated in order, as leaves and reads where `atomize`. A value read before an operand
    /// that holds statements is bound first, for those may change the local it reads.
    pub(super) fn operands(&mut self, sources: &[ExpressionId], atomize: bool) -> Result<Vec<ExpressionId>, NotDifferentiable> {
        let mut values: Vec<ExpressionId> = Vec::with_capacity(sources.len());
        for (at, source) in sources.iter().enumerate() {
            if at > 0 && self.differentiation.acts(*source) {
                for (value, earlier) in values.iter_mut().zip(sources) {
                    let held = !matches!(self.differentiation.builder.expression_kind(*value), Some(Expression::Real(_) | Expression::FloatBits(_) | Expression::Integer(_) | Expression::Bool(_) | Expression::Param(_) | Expression::Closure { .. }));
                    if held {
                        let dependence = self.depends(*earlier);
                        *value = self.bind(*value, &dependence)?;
                    }
                }
            }
            values.push(if atomize { self.atom(*source)? } else { self.lower(*source)? });
        }
        Ok(values)
    }

    /// The expression of `source`, which depends on `dependence` or holds a statement, over its operands written.
    fn form(&mut self, source: ExpressionId, dependence: &LaneDependence) -> Result<ExpressionId, NotDifferentiable> {
        let Some(data) = self.differentiation.builder.expression_data(source).cloned() else {
            return Err(NotDifferentiable { form: "an expression that is not in the IR", origin: Differentiation::no_origin(), pass: None });
        };
        let (kind, value_type, origin) = (data.kind, data.value_type, data.origin);
        match kind {
            Expression::Local(local) => Ok(self.read(self.layout.slot(local), &origin)),
            // the block reads what the solve gives for an `ac_stim`: its magnitude and phase run in the function of its site
            // alone, which a small-signal analysis asks, so they are no operand of the block
            Expression::Stimulus { .. } => self.copied(source),
            Expression::Binary { operator: operator @ (BinaryOp::And | BinaryOp::Or), left, right } => {
                let left = self.lower(left)?;
                let (statements, right) = self.apart(right, false)?;
                let right = self.enclosed(statements, right, &ValueType::Bool, &origin);
                Ok(self.add(Expression::Binary { operator, left, right }, value_type, &origin))
            }
            Expression::If { condition, then, otherwise } => self.choice(condition, [then, otherwise], dependence, &value_type, &origin),
            Expression::Block { statements, value } => {
                for statement in statements {
                    self.statement(statement)?;
                }
                match value {
                    Some(value) => self.lower(value),
                    None => Ok(self.add(Expression::Unit, value_type, &origin)),
                }
            }
            kind @ (Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. }) => self.looped(kind, dependence, &value_type, &origin),
            kind @ (Expression::Break(_) | Expression::Continue | Expression::Return(_)) => self.exit(&kind, &value_type, &origin),
            Expression::Call { function, arguments } => self.call(function, &arguments, dependence, &value_type, &origin),
            Expression::CallValue { .. } | Expression::Dispatch { .. } => Err(NotDifferentiable { form: Differentiation::FUNCTION_VALUE_IN_A_PARTIAL, origin, pass: None }),
            // the limiter stays the closure it is, evaluated by the limit's own function
            Expression::Limit { site, unlimited, limiter, seed } => {
                let unlimited = self.atom(unlimited)?;
                let limiter = self.differentiation.moved(limiter, self.layout)?;
                let seed = seed.map(|seed| self.lower(seed)).transpose()?;
                let written = Expression::Limit { site, unlimited, limiter, seed };
                if self.layout == TangentLayout::IN_PLACE && self.differentiation.builder.expression_kind(source) == Some(&written) {
                    return Ok(source);
                }
                Ok(self.add(written, value_type, &origin))
            }
            Expression::Closure { .. } => self.differentiation.moved(source, self.layout),
            kind if kind.operands().is_empty() => self.differentiation.moved(source, self.layout),
            kind => {
                let operands = self.operands(&kind.operands(), true)?;
                let rebuilt = kind.with_operands(&operands).ok_or_else(|| NotDifferentiable { form: "a form whose operands cannot be replaced", origin: origin.clone(), pass: None })?;
                // unchanged, it is the source: what is known of it by its id still holds
                if self.layout == TangentLayout::IN_PLACE && rebuilt == kind {
                    return Ok(source);
                }
                Ok(self.add(rebuilt, value_type, &origin))
            }
        }
    }

    // ---- locals and statements -----------------------------------------------------

    /// A new expression of the code written.
    pub(super) fn add(&mut self, kind: Expression, value_type: ValueType, origin: &IrOrigin) -> ExpressionId {
        self.differentiation.add_expression(kind, value_type, origin)
    }

    /// The type of the local `local` of the code written.
    pub(super) fn local_type(&self, local: u32) -> ValueType {
        self.differentiation.frame.as_ref().map_or(ValueType::Unit, |frame| frame.local_type(local))
    }

    /// A read of the local `local` of the code written.
    pub(super) fn read(&mut self, local: u32, origin: &IrOrigin) -> ExpressionId {
        let value_type = self.local_type(local);
        self.add(Expression::Local(local), value_type, origin)
    }

    /// Appends `statement` to the list being written.
    pub(super) fn write(&mut self, statement: Statement, origin: &IrOrigin) -> Result<(), NotDifferentiable> {
        self.differentiation.write(statement, origin).map(|_| ())
    }

    /// A new local of the code written.
    pub(super) fn fresh(&mut self, name: &str, value_type: ValueType, origin: &IrOrigin) -> Result<u32, NotDifferentiable> {
        self.differentiation.fresh_local(name.into(), value_type, false, origin)
    }

    /// The tangent local of `local` by `lane`, made when first asked, assignable as the local is.
    pub(super) fn slot(&mut self, local: u32, lane: u32, origin: &IrOrigin) -> Result<u32, NotDifferentiable> {
        if let Some(slot) = self.slots.get(&lane).and_then(|held| held.get(&local)) {
            return Ok(*slot);
        }
        let Some(held) = self.differentiation.frame.as_ref().and_then(|frame| frame.locals.get(local as usize)).cloned() else {
            return Err(NotDifferentiable { form: "a local outside a function", origin: origin.clone(), pass: None });
        };
        let slot = self.differentiation.fresh_local(format!("d{}_{lane}", held.name), held.value_type, held.mutable, origin)?;
        self.slots.entry(lane).or_default().insert(local, slot);
        Ok(slot)
    }

    /// The tangent of `value`, written, by `lane`; where its rule reads the value itself it reads the local `bound` to it.
    pub(super) fn tangent(&mut self, lane: u32, value: ExpressionId, bound: Option<u32>) -> Result<Tangent, NotDifferentiable> {
        let column = self.unit.columns.get(lane as usize).copied().unwrap_or(ReadColumn::Noise(u32::MAX));
        self.differentiation.variable = Variable::Read(column);
        let held = self.slots.remove(&lane).unwrap_or_default();
        if let Some(frame) = self.differentiation.frame.as_mut() {
            frame.tangent_of = held;
            frame.root = bound.map(|local| (value, local));
        }
        let tangent = self.differentiation.tangent(value);
        if let Some(frame) = self.differentiation.frame.as_mut() {
            frame.root = None;
            self.slots.insert(lane, std::mem::take(&mut frame.tangent_of));
        }
        tangent
    }

    /// `tangent` of `value` as an expression, `value` read again where the zero of a composite is made of it.
    pub(super) fn tangent_value(&mut self, tangent: Tangent, value: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        self.differentiation.written_tangent(tangent, value, origin)
    }

    /// Binds `value` to a new local with the tangents `dependence` asks, and reads it.
    pub(super) fn bind(&mut self, value: ExpressionId, dependence: &LaneDependence) -> Result<ExpressionId, NotDifferentiable> {
        let (value_type, origin) = (self.differentiation.type_of(value), self.differentiation.origin_of(value));
        let local = self.fresh("value$", value_type, &origin)?;
        self.define(local, value, dependence, dependence)?;
        Ok(self.read(local, &origin))
    }

    /// `let local = value;`, followed by the tangent of the local by each lane of `held`, what the local depends on; by
    /// a lane `value` does not depend on, `given`, it is 0.
    pub(super) fn define(&mut self, local: u32, value: ExpressionId, held: &LaneDependence, given: &LaneDependence) -> Result<(), NotDifferentiable> {
        let (value_type, origin) = (self.differentiation.type_of(value), self.differentiation.origin_of(value));
        let lanes: Vec<u32> = held.lanes().into_iter().collect();
        let moved = given.lanes();
        if value_type.is_float() {
            self.differentiation.width = value_type;
        }
        if let Some(Expression::Method { method: ValueMethod::FiniteOrZero, receiver, .. }) = self.differentiation.builder.expression_kind(value)
            && !moved.is_empty()
        {
            let receiver = *receiver;
            return self.define_finite(local, receiver, &lanes, &origin);
        }
        self.write(Statement::Let { local, initial_value: value }, &origin)?;
        let slopes = self.slopes(value, local, &moved.iter().collect::<Vec<_>>(), &origin)?;
        for lane in lanes {
            let tangent = match &slopes {
                _ if !moved.contains(lane) => Tangent::Zero,
                Some(slopes) => self.tangent_from_slopes(slopes, lane, &origin)?,
                None => self.tangent(lane, value, Some(local))?,
            };
            let slot = self.slot(local, lane, &origin)?;
            let read = self.read(local, &origin);
            let tangent = self.tangent_value(tangent, read, &origin);
            self.write(Statement::Let { local: slot, initial_value: tangent }, &origin)?;
            self.tangent_statements += 1;
        }
        Ok(())
    }

    /// `let local = receiver.finite_or_zero();` in the meaning of a dual number: a tangent that is not finite zeroes the
    /// value and every tangent, tested once before the value.
    fn define_finite(&mut self, local: u32, receiver: ExpressionId, lanes: &[u32], origin: &IrOrigin) -> Result<(), NotDifferentiable> {
        let mut tangents = Vec::with_capacity(lanes.len());
        let read = self.differentiation.again(receiver);
        let mut finite = self.add(Expression::Method { method: ValueMethod::IsFinite, receiver: read, arguments: Vec::new() }, ValueType::Bool, origin);
        for lane in lanes {
            let tangent = self.tangent(*lane, receiver, None)?;
            if let Tangent::Of(tangent) = tangent {
                let read = self.differentiation.again(tangent);
                let this = self.add(Expression::Method { method: ValueMethod::IsFinite, receiver: read, arguments: Vec::new() }, ValueType::Bool, origin);
                finite = self.add(Expression::Binary { operator: BinaryOp::And, left: finite, right: this }, ValueType::Bool, origin);
            }
            tangents.push(tangent);
        }
        let test = self.fresh("finite$", ValueType::Bool, origin)?;
        self.write(Statement::Let { local: test, initial_value: finite }, origin)?;
        let value = self.differentiation.again(receiver);
        let value = self.unless_not_finite(test, value, origin);
        self.write(Statement::Let { local, initial_value: value }, origin)?;
        for (lane, tangent) in lanes.iter().zip(tangents) {
            let tangent = match tangent {
                Tangent::Of(tangent) => self.unless_not_finite(test, tangent, origin),
                Tangent::Zero => self.differentiation.zero_of(&self.local_type(local), origin),
            };
            let slot = self.slot(local, *lane, origin)?;
            self.write(Statement::Let { local: slot, initial_value: tangent }, origin)?;
            self.tangent_statements += 1;
        }
        Ok(())
    }

    /// `if test { value } else { 0.0 }`.
    fn unless_not_finite(&mut self, test: u32, value: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        let value_type = self.differentiation.type_of(value);
        let condition = self.read(test, origin);
        let zero = self.differentiation.zero_of(&value_type, origin);
        self.add(Expression::If { condition, then: value, otherwise: zero }, value_type, origin)
    }

    /// The factors of the tangent of `value`, bound to `local`, each written once, for a quotient or a method that more
    /// than one of `lanes` differentiates.
    fn slopes(&mut self, value: ExpressionId, local: u32, lanes: &[u32], origin: &IrOrigin) -> Result<Option<BoundSlopes>, NotDifferentiable> {
        if lanes.len() < 2 || !self.differentiation.type_of(value).is_float() {
            return Ok(None);
        }
        let (operands, method) = match self.differentiation.builder.expression_kind(value) {
            Some(Expression::Binary { operator: BinaryOp::Div, left, right }) => (vec![*left, *right], None),
            Some(Expression::Method { method, receiver, arguments }) => match method {
                ValueMethod::Exp | ValueMethod::Ln | ValueMethod::Sqrt | ValueMethod::Cbrt | ValueMethod::Ln1p | ValueMethod::ExpM1 | ValueMethod::Sin | ValueMethod::Cos | ValueMethod::Tan | ValueMethod::Sinh | ValueMethod::Cosh | ValueMethod::Tanh | ValueMethod::Asin | ValueMethod::Acos | ValueMethod::Atan | ValueMethod::Log10 | ValueMethod::Log2 | ValueMethod::Abs | ValueMethod::Powi => (vec![*receiver], Some((*method, arguments.clone()))),
                ValueMethod::Atan2 | ValueMethod::Powf | ValueMethod::Hypot | ValueMethod::RemEuclid | ValueMethod::MulAdd => (std::iter::once(*receiver).chain(arguments.iter().copied()).collect(), Some((*method, arguments.clone()))),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        let mut moving = vec![false; operands.len()];
        for lane in lanes {
            for (operand, moves) in operands.iter().zip(moving.iter_mut()) {
                *moves |= self.tangent(*lane, *operand, None)? != Tangent::Zero;
            }
        }
        let bound = self.read(local, origin);
        let mut slopes = BoundSlopes { factors: Vec::new(), guarded: method.is_some(), addend: None };
        match method {
            None => self.quotient_factors(&mut slopes, (operands[0], operands[1], bound), &moving, origin),
            Some((method, arguments)) => self.method_factors(&mut slopes, (method, operands[0], &arguments, bound), &moving, origin)?,
        }
        for factor in 0..slopes.factors.len() {
            slopes.factors[factor].1 = self.held(slopes.factors[factor].1, origin)?;
        }
        Ok(Some(slopes))
    }

    /// `1.0 / b` and `-q / b` of the quotient `q` of `a` and `b`.
    fn quotient_factors(&mut self, slopes: &mut BoundSlopes, (dividend, divisor, quotient): (ExpressionId, ExpressionId, ExpressionId), moving: &[bool], origin: &IrOrigin) {
        if moving[0] {
            let one = self.differentiation.one(origin);
            let read = self.differentiation.again(divisor);
            let factor = self.differentiation.quotient(one, read, origin);
            slopes.factors.push((dividend, factor));
        }
        if moving[1] {
            let value = self.differentiation.again(quotient);
            let negated = self.differentiation.negate(value, origin);
            let read = self.differentiation.again(divisor);
            let factor = self.differentiation.quotient(negated, read, origin);
            slopes.factors.push((divisor, factor));
        }
    }

    /// The factors of a method of one argument or of two.
    fn method_factors(&mut self, slopes: &mut BoundSlopes, (method, receiver, arguments, whole): (ValueMethod, ExpressionId, &[ExpressionId], ExpressionId), moving: &[bool], origin: &IrOrigin) -> Result<(), NotDifferentiable> {
        if !matches!(method, ValueMethod::Atan2 | ValueMethod::Powf | ValueMethod::Hypot | ValueMethod::RemEuclid | ValueMethod::MulAdd) {
            if moving[0] {
                let factor = DualRules.slope(&mut self.differentiation, method, receiver, arguments, whole, origin)?;
                slopes.factors.push((receiver, factor));
            }
            return Ok(());
        }
        let call = DualRules::method_call(method, receiver, arguments, whole);
        if moving[0] {
            let factor = DualRules.receiver_factor(&mut self.differentiation, &call, origin);
            slopes.factors.push((receiver, factor));
        }
        if moving[1] {
            let factor = DualRules.other_factor(&mut self.differentiation, &call, origin);
            slopes.factors.push((arguments[0], factor));
        }
        slopes.addend = arguments.get(1).copied();
        Ok(())
    }

    /// `factor`, bound to a local unless it is one or a leaf.
    fn held(&mut self, factor: ExpressionId, origin: &IrOrigin) -> Result<ExpressionId, NotDifferentiable> {
        if self.is_atom(factor) {
            return Ok(factor);
        }
        let value_type = self.differentiation.type_of(factor);
        let local = self.fresh("slope$", value_type, origin)?;
        self.write(Statement::Let { local, initial_value: factor }, origin)?;
        Ok(self.read(local, origin))
    }

    /// The tangent by `lane` of the operation whose factors are `slopes`.
    fn tangent_from_slopes(&mut self, slopes: &BoundSlopes, lane: u32, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let mut sum: Option<ExpressionId> = None;
        for (operand, factor) in &slopes.factors {
            let Tangent::Of(moved) = self.tangent(lane, *operand, None)? else { continue };
            let factor = self.differentiation.again(*factor);
            let part = if slopes.guarded { DualRules.chained(&mut self.differentiation, factor, moved, origin) } else { self.differentiation.product(factor, moved, origin) };
            sum = Some(match sum {
                Some(sum) => self.differentiation.sum(sum, part, origin),
                None => part,
            });
        }
        if let Some(addend) = slopes.addend
            && let Tangent::Of(moved) = self.tangent(lane, addend, None)?
        {
            sum = Some(match sum {
                Some(sum) => self.differentiation.sum(sum, moved, origin),
                None => moved,
            });
        }
        Ok(sum.map_or(Tangent::Zero, |sum| self.differentiation.tangent_expression(sum)))
    }

    /// Writes `statement` of the source with its tangent statements.
    pub(super) fn statement(&mut self, statement: StatementId) -> Result<(), NotDifferentiable> {
        let Some(data) = self.differentiation.builder.statement_kind(statement).cloned() else { return Ok(()) };
        if self.is_inert(Inert::Statement(statement)) {
            return self.keep(statement, &Differentiation::no_origin());
        }
        match data {
            Statement::Let { local, initial_value } => {
                let value = self.lower(initial_value)?;
                if self.differentiation.leaves(initial_value) {
                    return Ok(());
                }
                let held = self.unit.locals.get(local as usize).cloned().unwrap_or_default();
                let given = self.depends(initial_value);
                if self.layout == TangentLayout::IN_PLACE && value == initial_value && held.is_still() {
                    return self.keep(statement, &self.differentiation.origin_of(value));
                }
                self.define(self.layout.slot(local), value, &held, &given)
            }
            Statement::Expression(expression) => {
                let value = self.lower(expression)?;
                if matches!(self.differentiation.builder.expression_kind(value), Some(Expression::Local(_) | Expression::Unit | Expression::Real(_) | Expression::Integer(_) | Expression::Bool(_))) {
                    return Ok(());
                }
                let origin = self.differentiation.origin_of(value);
                if self.layout == TangentLayout::IN_PLACE && value == expression {
                    return self.keep(statement, &origin);
                }
                self.write(Statement::Expression(value), &origin)
            }
            Statement::Assign { place, operator, value } => {
                let part = self.unit.locals.get(place.local as usize).map(|held| held.at(&UnitWalk::steps(&place))).unwrap_or_default();
                let still = self.layout == TangentLayout::IN_PLACE && part.is_still() && self.depends(value).is_still() && !self.must_walk(value) && place.index_operands().all(|index| !self.must_walk(index));
                if still {
                    return self.keep(statement, &self.differentiation.origin_of(value));
                }
                self.assign(place, operator, value, !self.values_only.contains(&statement))
            }
            mut other => {
                let operands = other.operands();
                let values = self.operands(&operands, false)?;
                if self.layout == TangentLayout::IN_PLACE && values == operands {
                    return self.keep(statement, &Differentiation::no_origin());
                }
                for (operand, value) in other.operands_mut().into_iter().zip(values) {
                    *operand = value;
                }
                self.write(other, &Differentiation::no_origin())
            }
        }
    }

    /// `place = value;` or `place op= value;`, then, where `moves`, the tangent of the place by each lane the part
    /// written depends on.
    fn assign(&mut self, place: Place, operator: Option<BinaryOp>, value: ExpressionId, moves: bool) -> Result<(), NotDifferentiable> {
        let origin = self.differentiation.origin_of(value);
        let part = self.unit.locals.get(place.local as usize).map(|held| held.at(&UnitWalk::steps(&place))).unwrap_or_default();
        let local = self.layout.slot(place.local);
        if part.is_still() || !moves {
            let (path, value) = if operator.is_some() {
                let path = self.path(&place.path, false)?;
                (path, self.lower(value)?)
            } else {
                self.stored(value, &place.path, false)?
            };
            return self.write(Statement::Assign { place: Place { local, path }, operator, value }, &origin);
        }
        let (path, value) = match operator {
            None => self.stored(value, &place.path, true)?,
            Some(operator) => {
                let path = self.path(&place.path, true)?;
                let local_type = self.local_type(local);
                let read_path = self.path_again(&path);
                let (mut held, part_type) = self.differentiation.place_read(local, &local_type, &read_path, &origin);
                // what the place held is read before the value runs
                if self.differentiation.acts(value) {
                    held = self.bind(held, &part)?;
                }
                let value = self.atom(value)?;
                let held = if self.is_atom(held) { held } else { self.bind(held, &part)? };
                let combined = self.add(Expression::Binary { operator, left: held, right: value }, part_type, &origin);
                let combined = self.bind(combined, &part)?;
                (path, combined)
            }
        };
        let written = self.path_again(&path);
        self.write(Statement::Assign { place: Place { local, path: written }, operator: None, value }, &origin)?;
        for lane in part.lanes() {
            let tangent = self.tangent(lane, value, None)?;
            let read = self.differentiation.again(value);
            let tangent = self.tangent_value(tangent, read, &origin);
            let slot = self.slot(local, lane, &origin)?;
            let path = self.path_again(&path);
            self.write(Statement::Assign { place: Place { local: slot, path }, operator: None, value: tangent }, &origin)?;
            self.tangent_statements += 1;
        }
        Ok(())
    }

    /// The path and the value of `place = value`, evaluated in the order the statement gives them: the value, then each
    /// index of the place, so that an index that writes what the value reads does not change the value stored.
    fn stored(&mut self, value: ExpressionId, path: &[Projection], atomize: bool) -> Result<(Vec<Projection>, ExpressionId), NotDifferentiable> {
        let sources: Vec<ExpressionId> = std::iter::once(value).chain(Self::indexes(path)).collect();
        let values = self.operands(&sources, atomize)?;
        Ok((Self::over_indexes(path, &values[1..]), values[0]))
    }

    /// The indexes of `path`, in the order written.
    fn indexes(path: &[Projection]) -> impl Iterator<Item = ExpressionId> + '_ {
        path.iter().filter_map(|step| match step {
            Projection::Index(index) => Some(*index),
            _ => None,
        })
    }

    /// `path` with its indexes replaced by `indexes`, in the order written.
    fn over_indexes(path: &[Projection], indexes: &[ExpressionId]) -> Vec<Projection> {
        let mut given = indexes.iter();
        path.iter().map(|step| match step {
            Projection::Index(index) => Projection::Index(given.next().copied().unwrap_or(*index)),
            field => *field,
        }).collect()
    }

    /// The indexes of `path` written, evaluated in the order written.
    fn path(&mut self, path: &[Projection], atomize: bool) -> Result<Vec<Projection>, NotDifferentiable> {
        let sources: Vec<ExpressionId> = Self::indexes(path).collect();
        let values = self.operands(&sources, atomize)?;
        Ok(Self::over_indexes(path, &values))
    }

    /// Another read of each index of a path already written.
    fn path_again(&mut self, path: &[Projection]) -> Vec<Projection> {
        path.iter().map(|step| match step {
            Projection::Index(index) => Projection::Index(self.differentiation.again(*index)),
            field => *field,
        }).collect()
    }
}
