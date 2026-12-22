//! References (part I §3.1.5, §3.1.6, P2.8): the one path of every name that stands for a carrier or a node.
//!
//! IR functions are pure values (MD-64) and a reference is hardware, so a function with a parameter of a nature type is no IR
//! function. Each call is inlined where it stands, as the functions that emit are (`records.rs`): its value parameters bound to
//! locals holding the arguments, and each reference parameter bound in `DigitalScope::handles` to the caller's argument, the name
//! of a port or a signal of the frame the call is written in. A probe of the reference lowers to the terminals of that node, a
//! read of a discrete one to a read of that carrier (its value), and a carrier method on it to the method on that carrier.
//!
//! A `let` of a reference type whose initializer names one carrier is bound the same way. One whose carrier the run chooses (an
//! `if`, an element at an index the run computes, a function returning its argument under such a choice) is bound in
//! `DigitalScope::references`: the condition and the index are evaluated once, where the `let` stands, and a read or a commit
//! through the name dispatches on them.

use super::DigitalLowering;
use super::drive_overlaps::DriveWay;
use super::element_commits::PlaceTarget;
use super::elements::{ElementLookup, ElementRef};
use piperine_ir::{CarrierRole, Expression, ExpressionId as LoweredExpr, IrOrigin, Statement, StatementId as LoweredStmt, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::functions::FunctionLowering;
use crate::pom::{BlockNode, BodyExpressionId, BodyExpressionKind, BodyStatementKind, DeclarationId, DeclarationKind, PomResolution};
use crate::refusal::forms::ValueForm;
use crate::types::Callee;

/// The deepest chain of references followed (a reference of a reference, a function returning its argument).
const DEEPEST_REFERENCE: usize = 32;

/// What a `let` bound to a carrier the run chooses stands for.
#[derive(Clone)]
pub(in crate::elaboration) enum BoundReference {
    /// One place: a carrier, or one element of an array of carriers.
    Place(PlaceTarget),
    /// The place of one of two references, by a condition evaluated where the reference was bound.
    Choice {
        /// The condition, a read of the local that holds it.
        condition: LoweredExpr,
        /// What the name stands for where the condition holds.
        then: Box<BoundReference>,
        /// What it stands for where it does not.
        otherwise: Box<BoundReference>,
    },
}

impl BoundReference {
    /// The first place of the reference: all have the type a write through it has.
    fn first(&self) -> &PlaceTarget {
        match self {
            BoundReference::Place(place) => place,
            BoundReference::Choice { then, .. } => then.first(),
        }
    }
}

impl FunctionLowering<'_, '_, '_> {
    /// What the reference parameter of a call is bound to for the argument `arg`: the argument itself (a name in the frame of
    /// the call), or, when it names a reference parameter of the function being inlined, what that one is bound to. A call that
    /// returns its own argument stands for that argument.
    pub(in crate::elaboration) fn handle_argument_target(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId) -> BodyExpressionId {
        let arg = self.peel_parentheses(arg);
        let arg = self.digital().returned_argument(arg).unwrap_or(arg);
        if let BodyExpressionKind::Path(path) = &self.state.design.expression_node(arg).kind
            && let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution)
            && let Some(bound) = scope.digital.handles.get(&decl)
        {
            return *bound;
        }
        arg
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// The argument a call of `expr` returns when the function's body is one name of its own parameter, followed through such
    /// calls; `None` for any other expression.
    pub(in crate::elaboration) fn returned_argument(&mut self, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        let mut found = None;
        let mut at = self.peel_parentheses(expr);
        for _ in 0..DEEPEST_REFERENCE {
            let BodyExpressionKind::Call { .. } = self.state.design.expression_node(at).kind else { break };
            let Some(Callee::Function(function)) = self.state.types.callee(at) else { break };
            let Some(position) = self.returned_parameter(function) else { break };
            let slots = self.values().call_slots(at);
            let Some(Some(argument)) = slots.get(position).copied() else { break };
            at = self.peel_parentheses(argument);
            found = Some(at);
        }
        found
    }

    /// The position of the reference parameter the body of `function` is the name of, if it is one.
    fn returned_parameter(&self, function: DeclarationId) -> Option<usize> {
        let data = self.state.design.declaration_data(function);
        let DeclarationKind::Fn(written) = &data.kind else { return None };
        let body = written.body.as_ref()?;
        let [statement] = body.statements.as_slice() else { return None };
        let BodyStatementKind::Expression { expression, semi: false } = self.state.design.statement_node(*statement).kind else { return None };
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.peel_parentheses(expression)).kind else { return None };
        let Some(PomResolution::Declaration(named)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return None };
        let position = data.children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).position(|child| child == named)?;
        self.state.types.handle(named).then_some(position)
    }

    /// `let name: R = init;` of a discrete reference type `R`: the name stands for the carrier `init` names, or for the one of
    /// those it chooses between. `false` after a diagnostic.
    pub(in crate::elaboration) fn lower_reference_let(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, binding: DeclarationId, init: BodyExpressionId) -> bool {
        // a `let` in an unrolled loop is bound again each iteration: one of the two tables holds it
        scope.digital.handles.remove(&binding);
        scope.digital.references.remove(&binding);
        let init = self.returned_argument(init).unwrap_or(init);
        if self.names_one_carrier(scope, init, 0) {
            scope.digital.handles.insert(binding, init);
            return true;
        }
        let Some(reference) = self.bound_reference(scope, out, init, None, 0) else { return false };
        scope.digital.references.insert(binding, reference);
        true
    }

    /// Whether `expr` names one carrier that no value of the run chooses: a name, a field, or an element at indexes fixed at
    /// elaboration.
    fn names_one_carrier(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId, depth: usize) -> bool {
        if depth > DEEPEST_REFERENCE {
            return false;
        }
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.names_one_carrier(scope, inner, depth + 1),
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) else { return false };
                if scope.digital.references.contains_key(&decl) {
                    return false;
                }
                match scope.digital.handles.get(&decl).copied() {
                    Some(bound) if bound != expr => self.names_one_carrier(scope, bound, depth + 1),
                    _ => true,
                }
            }
            BodyExpressionKind::Field { .. } => true,
            BodyExpressionKind::Index { expression: base, index } => {
                let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
                self.state.constants.value(index, &bindings).is_ok() && self.names_one_carrier(scope, base, depth + 1)
            }
            _ => false,
        }
    }

    /// What `expr` stands for, its conditions and indexes evaluated into locals appended to `out`. `guard` is the condition
    /// under which this part is chosen: an index or a condition of a part not chosen is not evaluated. `None` after a
    /// diagnostic.
    fn bound_reference(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, expr: BodyExpressionId, guard: Option<LoweredExpr>, depth: usize) -> Option<BoundReference> {
        if depth > DEEPEST_REFERENCE {
            return self.unknown_reference(scope, expr);
        }
        match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Parenthesized(inner) => self.bound_reference(scope, out, inner, guard, depth + 1),
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution) else { return self.unknown_reference(scope, expr) };
                if let Some(reference) = scope.digital.references.get(&decl) {
                    return Some(reference.clone());
                }
                match scope.digital.handles.get(&decl).copied() {
                    Some(bound) if bound != expr => self.bound_reference(scope, out, bound, guard, depth + 1),
                    _ => self.named_place(scope, expr),
                }
            }
            BodyExpressionKind::Field { .. } => self.named_place(scope, expr),
            BodyExpressionKind::Index { .. } => match self.element_lookup(scope, expr) {
                ElementLookup::Found(element) => {
                    let origin = self.expression_origin(expr);
                    Some(BoundReference::Place(self.element_place(scope, out, element, guard, &origin)))
                }
                ElementLookup::Failed => None,
                ElementLookup::No => self.named_place(scope, expr),
            },
            BodyExpressionKind::If { condition, then, else_: Some(else_) } => {
                let origin = self.expression_origin(condition);
                let lowered = self.values().lower_expression(scope, condition)?;
                let lowered = self.guarded_value(lowered, guard, Expression::Bool(false), ValueType::Bool, &origin);
                let condition = self.held(scope, out, "reference.condition", lowered, &origin);
                let not = self.emit(Expression::Unary { operator: piperine_ir::UnaryOp::Not, expression: condition }, ValueType::Bool, origin.clone());
                let (under_then, under_else) = (self.both(guard, condition, &origin), self.both(guard, not, &origin));
                let then = self.block_reference(scope, out, &then, expr, Some(under_then), depth)?;
                let otherwise = self.bound_reference(scope, out, else_, Some(under_else), depth + 1)?;
                Some(BoundReference::Choice { condition, then: Box::new(then), otherwise: Box::new(otherwise) })
            }
            BodyExpressionKind::Block(block) => self.block_reference(scope, out, &block, expr, guard, depth),
            BodyExpressionKind::Call { .. } if guard.is_none() => {
                let Some(Callee::Function(function)) = self.state.types.callee(expr) else { return self.unknown_reference(scope, expr) };
                let slots = self.values().call_slots(expr);
                let (statements, body) = self.bind_inlined_arguments(scope, (expr, &slots), function)?;
                out.extend(statements);
                self.block_reference(scope, out, &body, expr, guard, depth)
            }
            _ => self.unknown_reference(scope, expr),
        }
    }

    /// What the value of the block `block` of `whole` stands for: the block holds one final expression.
    fn block_reference(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, block: &BlockNode, whole: BodyExpressionId, guard: Option<LoweredExpr>, depth: usize) -> Option<BoundReference> {
        let tail = match block.statements.as_slice() {
            [statement] => match self.state.design.statement_node(*statement).kind {
                BodyStatementKind::Expression { expression, semi: false } => Some(expression),
                _ => None,
            },
            _ => None,
        };
        match tail {
            Some(tail) => self.bound_reference(scope, out, tail, guard, depth + 1),
            None => self.unknown_reference(scope, whole),
        }
    }

    /// The refusal of a reference whose carriers are not known where it is bound.
    fn unknown_reference(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<BoundReference> {
        let span = self.state.design.expression_node(expr).span;
        self.elaboration.refuse(scope.values.file, span, ValueForm::ReferenceOfUnknownCarriers);
        None
    }

    /// The place of the carrier the name `expr` stands for.
    fn named_place(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId) -> Option<BoundReference> {
        let carrier = self.carrier_of(scope, expr)?;
        let carried = &self.state.digital.structure.carriers[carrier as usize];
        if carried.count.is_some() {
            return self.unknown_reference(scope, expr);
        }
        let value_type = carried.value_type.clone();
        Some(BoundReference::Place(PlaceTarget { carrier, element: None, constant: None, path: Vec::new(), value_type }))
    }

    /// The place of the element `element`, an index the run computes held in a local.
    fn element_place(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, element: ElementRef, guard: Option<LoweredExpr>, origin: &IrOrigin) -> PlaceTarget {
        let index = match element.constant {
            Some(_) => element.index,
            None => {
                let ty = self.type_of(element.index);
                let guarded = self.guarded_value(element.index, guard, Expression::Integer(0), ty, origin);
                self.held(scope, out, "reference.index", guarded, origin)
            }
        };
        let value_type = self.state.digital.structure.carriers[element.carrier as usize].value_type.clone();
        PlaceTarget { carrier: element.carrier, element: Some(index), constant: element.constant, path: Vec::new(), value_type }
    }

    /// `value` where `guard` holds, else `otherwise`; `value` itself with no guard.
    fn guarded_value(&mut self, value: LoweredExpr, guard: Option<LoweredExpr>, otherwise: Expression, ty: ValueType, origin: &IrOrigin) -> LoweredExpr {
        let Some(guard) = guard else { return value };
        let otherwise = self.emit(otherwise, ty.clone(), origin.clone());
        self.emit(Expression::If { condition: guard, then: value, otherwise }, ty, origin.clone())
    }

    /// `guard && condition`.
    fn both(&mut self, guard: Option<LoweredExpr>, condition: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        match guard {
            Some(guard) => self.emit(Expression::Binary { operator: piperine_ir::BinaryOp::And, left: guard, right: condition }, ValueType::Bool, origin.clone()),
            None => condition,
        }
    }

    /// A read of a new local named `name` holding `value`, its `let` appended to `out`.
    fn held(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, name: &str, value: LoweredExpr, origin: &IrOrigin) -> LoweredExpr {
        let ty = self.type_of(value);
        let local = self.store_local(scope, out, name.to_string(), value);
        self.emit(Expression::Local(local), ty, origin.clone())
    }

    /// A read of the reference `reference`: the value of the carrier it stands for.
    pub(in crate::elaboration) fn read_reference(&mut self, scope: &ElaboratorScope, reference: &BoundReference, origin: IrOrigin) -> LoweredExpr {
        match reference {
            BoundReference::Place(place) => match place.element {
                Some(index) => self.carrier_element_read(scope, ElementRef { carrier: place.carrier, index, constant: place.constant }, origin),
                None => self.carrier_read(place.carrier, origin),
            },
            BoundReference::Choice { condition, then, otherwise } => {
                let then = self.read_reference(scope, then, origin.clone());
                let otherwise = self.read_reference(scope, otherwise, origin.clone());
                let ty = self.type_of(then);
                self.emit(Expression::If { condition: *condition, then, otherwise }, ty, origin)
            }
        }
    }

    /// The reference a commit at `place` writes through: the name of a `let` of a reference type, followed to what it stands
    /// for. A name bound to one carrier gives that expression, one bound to a choice gives it.
    pub(super) fn committed_reference(&self, scope: &ElaboratorScope, place: BodyExpressionId) -> Option<(Option<BodyExpressionId>, Option<BoundReference>)> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.peel_parentheses(place)).kind else { return None };
        let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return None };
        if !self.state.types.handle(decl) || !matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Binding(_)) {
            return None;
        }
        Some((scope.digital.handles.get(&decl).copied(), scope.digital.references.get(&decl).cloned()))
    }

    /// The commit of `value` after `after` through the reference `reference`, the value and the delay evaluated once, as one
    /// commit of each place under the condition that chose it. `false` after a diagnostic.
    pub(super) fn lower_commit_through(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, reference: &BoundReference, place: BodyExpressionId, value: BodyExpressionId, after: Option<BodyExpressionId>) -> bool {
        let span = self.state.design.expression_node(place).span;
        // a resolved carrier is written with the type of its drive, which only the place of the carrier itself gives
        if self.writes_resolved(reference) {
            self.elaboration.refuse(scope.values.file, span, ValueForm::ReferenceOfUnknownCarriers);
            return false;
        }
        let wanted = reference.first().value_type.clone();
        let origin = self.expression_origin(place);
        let Some(value) = self.values().lower_stored(scope, value, &wanted) else { return false };
        let value = self.held(scope, out, "reference.value", value, &origin);
        let after = match after {
            Some(after) => {
                let Some(after) = self.values().lower_expression(scope, after) else { return false };
                Some(self.held(scope, out, "reference.delay", after, &origin))
            }
            None => None,
        };
        let statement = self.commit_statement(scope, reference, (span, &origin), value, after);
        out.push(statement);
        true
    }

    /// Whether a place of `reference` is a resolved carrier.
    fn writes_resolved(&self, reference: &BoundReference) -> bool {
        match reference {
            BoundReference::Place(place) => matches!(self.state.digital.structure.carriers[place.carrier as usize].role, CarrierRole::Resolved { .. }),
            BoundReference::Choice { then, otherwise, .. } => self.writes_resolved(then) || self.writes_resolved(otherwise),
        }
    }

    /// The statement that commits `value` to the place of `reference` the conditions choose.
    fn commit_statement(&mut self, scope: &ElaboratorScope, reference: &BoundReference, at: (crate::msl::Span, &IrOrigin), value: LoweredExpr, after: Option<LoweredExpr>) -> LoweredStmt {
        let (span, origin) = at;
        match reference {
            BoundReference::Place(place) => {
                self.record_drive_site(place, DriveWay::Commit, scope.values.file, span);
                self.state.digital.structure.committed.insert(place.carrier);
                self.statement(Statement::Commit { carrier: place.carrier, value, after, target: place.commit_target() })
            }
            BoundReference::Choice { condition, then, otherwise } => {
                let then = self.commit_statement(scope, then, at, value, after);
                let otherwise = self.commit_statement(scope, otherwise, at, value, after);
                let then = self.emit(Expression::Block { statements: vec![then], value: None }, ValueType::Unit, origin.clone());
                let otherwise = self.emit(Expression::Block { statements: vec![otherwise], value: None }, ValueType::Unit, origin.clone());
                let chosen = self.emit(Expression::If { condition: *condition, then, otherwise }, ValueType::Unit, origin.clone());
                self.statement(Statement::Expression(chosen))
            }
        }
    }
}
