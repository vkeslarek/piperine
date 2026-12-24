//! Places and assignment (§1.5.12, §1.7.5, §1.7.7): `place = value`, `place op= value`, and the
//! locals declared without a value (`let x;`). Every local is a place: a name a `let` or the
//! pattern of a `match` arm, an `if let`, a `while let` or a `for` binds. A parameter of a function
//! or of a closure, `self`, a name a closure captures, a body `let`, a `const`, a param and a
//! carrier are not. An assignment to anything that is not a place, and a read of a local before
//! it is assigned, are `E0183`, naming the target.

use std::collections::{BTreeMap, BTreeSet};

use crate::msl::Span;
use crate::pom::{BinaryOperator, BindingOrigin, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FileId, PomResolution};

use super::ExpressionTyping;
use crate::types::CheckedType;

/// The local a place is rooted in, and whether the place goes below it (a field or an element).
struct Root {
    local: DeclarationId,
    projected: bool,
}

/// What the checker records about places while it types a body (§1.5.12).
#[derive(Debug, Default)]
pub(in crate::types) struct Places {
    /// The spans of the closures whose body is being typed, the innermost last.
    closures: Vec<Span>,
    /// The locals some assignment of the body writes: the elaborator makes exactly these assignable.
    assigned: BTreeSet<DeclarationId>,
    /// Each assignment of each local, in the order they were typed: what decides whether its value depends on the run (§1.4.7).
    writes: BTreeMap<DeclarationId, Vec<WrittenValue>>,
}

/// One assignment of a local.
#[derive(Debug, Clone, Copy)]
pub(in crate::types) struct WrittenValue {
    /// The assignment expression, `place = value` or `place op= value`.
    pub(in crate::types) assignment: BodyExpressionId,
    /// The value it writes.
    pub(in crate::types) value: BodyExpressionId,
    /// Whether it is written inside a closure, which may run any number of times.
    pub(in crate::types) in_closure: bool,
}

impl Places {
    /// A closure whose body starts being typed.
    pub(in crate::types) fn enter_closure(&mut self, span: Span) {
        self.closures.push(span);
    }

    /// The closure whose body was being typed is done.
    pub(in crate::types) fn leave_closure(&mut self) {
        self.closures.pop();
    }

    /// Whether an assignment at `at` to a name declared at `declared` writes a name a closure
    /// captures: the assignment is inside a closure that the declaration is outside of (§1.5.14).
    fn is_captured(&self, declared: Span, at: Span) -> bool {
        self.closures.iter().any(|closure| closure.start <= at.start && at.end <= closure.end && !(closure.start <= declared.start && declared.end <= closure.end))
    }

    /// Records that a body assigns `local` the value `value` at the assignment `assignment`.
    fn record(&mut self, local: DeclarationId, assignment: BodyExpressionId, value: BodyExpressionId) {
        self.assigned.insert(local);
        let in_closure = !self.closures.is_empty();
        self.writes.entry(local).or_default().push(WrittenValue { assignment, value, in_closure });
    }

    /// The assignments of `local`, in the order they were typed.
    pub(super) fn writes_of(&self, local: DeclarationId) -> &[WrittenValue] {
        self.writes.get(&local).map_or(&[], Vec::as_slice)
    }

    /// The locals the checked bodies assign.
    pub(super) fn into_assigned(self) -> BTreeSet<DeclarationId> {
        self.assigned
    }
}

impl ExpressionTyping<'_, '_> {
    /// Whether the local `local` was bound to a node or an array of nodes: it names that hardware and holds no value (§1.4.7).
    fn names_a_node(&self, local: DeclarationId) -> bool {
        self.state.result.locals.get(&local).is_some_and(|ty| matches!(ty.innermost(), CheckedType::Node(_) | CheckedType::AnyNode))
    }

    /// `place = value` or `place op= value`: the type `()` (§1.5.12). The value is typed before
    /// the place is marked assigned, so `x = x + 1` reads an unassigned `x` as the error it is.
    pub(super) fn assignment(&mut self, expr: BodyExpressionId, op: Option<BinaryOperator>, lhs: BodyExpressionId, rhs: BodyExpressionId) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let target = self.assignable(file, lhs);
        // a reference stands for the carrier it was bound to: it is committed through, never assigned (§3.1.5)
        if let Some(root) = &target
            && self.modules().is_binding(root.local)
            && (self.state.result.handles.contains(&root.local) || self.names_a_node(root.local))
        {
            let span = self.state.design.expression_node(lhs).span;
            self.coded(file, "E0133", span, "a bound reference is not assigned: a commit writes the carrier it stands for".to_string(), "an assignment to a reference");
            self.infer(rhs);
            return Some(CheckedType::Unit);
        }
        let pending = target.as_ref().is_some_and(|root| !root.projected && self.state.values.deferred.contains(&root.local) && !self.state.result.locals.contains_key(&root.local));
        let place = match (op, pending) {
            (None, true) => None,
            (None, false) => self.place_type(lhs, target.as_ref()),
            (Some(_), _) => self.infer(lhs),
        };
        match (op, place) {
            // `total = k`: the value meets the place, so an integer literal's open type the local holds is fixed by it (§1.4.4)
            (None, Some(place)) => self.check(rhs, &place),
            // `let g; g = idf;` of a generic function waits for its first call, as `let g = idf;` does (§1.4.4)
            (None, None) if let Some(root) = &target && self.generic_function_named(rhs).is_some() => {
                self.state.values.pending_functions.entry(root.local).or_default().push(rhs);
            }
            (None, None) => {
                // `let x;` takes the type of its first assignment, where the values assigned to it meet (§1.2.11).
                if let (Some(found), Some(root)) = (self.infer_held(rhs), &target) {
                    if matches!(found.innermost(), CheckedType::Node(_) | CheckedType::AnyNode) {
                        let span = self.state.design.expression_node(lhs).span;
                        self.coded(file, "E0133", span, "a `let` of a reference type binds its reference where it is declared".to_string(), "a reference with no initializer");
                        self.state.values.poisoned.insert(root.local);
                        return Some(CheckedType::Unit);
                    }
                    let opened = self.opened(&found);
                    self.state.result.locals.insert(root.local, opened);
                }
            }
            (Some(op), Some(place)) => {
                let found = self.binary(expr, op, lhs, rhs);
                let place = self.resolved(&place);
                if let Some(found) = found
                    && !self.generics().compatible(expr, &found, &place)
                {
                    let span = self.state.design.expression_node(expr).span;
                    self.mismatch(file, span, &place, &found);
                }
            }
            (Some(_), None) => {
                self.infer(rhs);
            }
        }
        if let Some(root) = target {
            self.state.values.flow.assigned.assign(root.local);
            self.state.values.places.record(root.local, expr, rhs);
        }
        Some(CheckedType::Unit)
    }

    /// The type of the place `lhs` without reading it: a local's recorded type, or, below a local,
    /// the type of the whole expression.
    fn place_type(&mut self, lhs: BodyExpressionId, target: Option<&Root>) -> Option<CheckedType> {
        match target {
            Some(Root { local, projected: false }) => self.state.result.locals.get(local).cloned(),
            Some(_) => self.infer_held(lhs),
            None => None,
        }
    }

    /// The local `lhs` is rooted in, when `lhs` is a place that may be assigned; otherwise
    /// `E0183` naming the target, and `None`.
    fn assignable(&mut self, file: FileId, lhs: BodyExpressionId) -> Option<Root> {
        let span = self.state.design.expression_node(lhs).span;
        if self.writes_a_range(lhs) {
            self.not_a_place(file, span, "a range index is not a place (§1.5.9): assign the elements it covers".to_string());
            return None;
        }
        let Some((decl, projected)) = self.place_root(lhs) else {
            self.not_a_place(file, span, "the left side of an assignment is not a place".to_string());
            return None;
        };
        let data = self.state.design.declaration_data(decl).clone();
        let name = data.name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let why = match &data.kind {
            DeclarationKind::Binding(binding) => match binding.origin {
                BindingOrigin::Local | BindingOrigin::MatchArm | BindingOrigin::For | BindingOrigin::IfLet if self.state.values.places.is_captured(data.span, span) => "a name a closure captures",
                BindingOrigin::Local | BindingOrigin::MatchArm | BindingOrigin::For | BindingOrigin::IfLet => return Some(Root { local: decl, projected }),
                BindingOrigin::ClosureParam => "a closure parameter",
                BindingOrigin::BodyLet => "a body `let`",
                BindingOrigin::GenerationFor => "a generation `for` binding",
            },
            DeclarationKind::FnParam(_) if name == crate::msl::words::PathWord::SELF_VALUE => "`self`, a copy of the receiver",
            DeclarationKind::FnParam(_) => "a function parameter",
            DeclarationKind::Param(_) => "a param",
            DeclarationKind::Port(_) if !self.state.result.carriers.contains_key(&decl) => "a port",
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) => "a carrier",
            DeclarationKind::Const(_) => "a `const`",
            _ => "not a place",
        };
        self.not_a_place(file, span, format!("cannot assign to `{name}`: it is {why}, and only a local that a `let` or a pattern binds is a place (§1.5.12)"));
        None
    }

    /// Whether the place `expr` goes through an index that is a range, `b[1..3]`, which names no place (§1.5.9).
    fn writes_a_range(&self, expr: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.writes_a_range(*inner),
            BodyExpressionKind::Field { expression: expr, .. } => self.writes_a_range(*expr),
            BodyExpressionKind::Index { expression: expr, index } => matches!(self.state.design.expression_node(*index).kind, BodyExpressionKind::Range { .. }) || self.writes_a_range(*expr),
            _ => false,
        }
    }

    /// The local a place expression is rooted in: through parentheses, fields and indexes to a name.
    fn place_root(&self, expr: BodyExpressionId) -> Option<(DeclarationId, bool)> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.place_root(*inner),
            BodyExpressionKind::Field { expression: expr, .. } | BodyExpressionKind::Index { expression: expr, .. } => self.place_root(*expr).map(|(local, _)| (local, true)),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) => Some((decl, false)),
                _ => None,
            },
            _ => None,
        }
    }

    /// `E0183` for an assignment target that is not a place.
    fn not_a_place(&mut self, file: FileId, span: Span, message: String) {
        self.coded(file, "E0183", span, message, "not a place");
    }

    /// `E0183` for a read of a local declared without a value before it is assigned (§1.7.5).
    pub(super) fn read_before_assignment(&mut self, file: FileId, span: Span, local: DeclarationId) -> bool {
        if !self.state.values.deferred.contains(&local) || self.state.values.flow.assigned.definitely(local) {
            return false;
        }
        let name = self.state.design.declaration_data(local).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        self.coded(file, "E0183", span, format!("`{name}` is read before it is assigned on every path (§1.7.5)"), "read before assignment");
        true
    }
}
