//! What an optional expression holds, read by its value and never by its spelling (§14.6.2): `None` and `Some(..)` however they
//! are passed on, through parentheses and blocks, a param's default, a `const`, a `let`, an `if`, a `match` and a function's
//! result. The `max` of a `delay` is read this way: a delay line with no `max` is sized by `td`, so which of the two holds
//! decides the position `td` stands at.

use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, Design, PomResolution};

use crate::types::CheckedType;

use super::BindingValues;
use super::held::FunctionFlow;

/// What an optional expression is known to hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::types) enum OptionalValue {
    /// `None`, left out or the value of every way the expression is read.
    Absent,
    /// A `Some(..)` however it is reached.
    Present,
    /// The value input of the enclosing module the expression is: the caller gives it.
    Input(DeclarationId),
    /// More than one of the above, or a value no read of the design settles (a param with no default).
    Either,
}

impl OptionalValue {
    /// What an expression that is this in one way and `other` in another holds.
    fn join(self, other: OptionalValue) -> OptionalValue {
        if self == other { self } else { OptionalValue::Either }
    }

    /// Whether the value may be `None`: the `td` of a `delay` it is the `max` of is bounded by nothing else.
    pub(in crate::types) fn may_be_absent(self) -> bool {
        matches!(self, OptionalValue::Absent | OptionalValue::Either)
    }
}

/// The reader of optional values over a design, a `let` read through by `bindings`.
pub(in crate::types) struct OptionalValues<'s> {
    /// The design the expressions are written in.
    design: &'s Design,
    /// The value a `let` stands for.
    bindings: &'s BindingValues,
    /// The type the check gave each expression: one that is no optional is a value given as `Some(..)`, whatever its form.
    types: &'s [Option<CheckedType>],
}

impl<'s> OptionalValues<'s> {
    /// A reader over `design`.
    pub(in crate::types) fn new(design: &'s Design, bindings: &'s BindingValues, types: &'s [Option<CheckedType>]) -> Self {
        OptionalValues { design, bindings, types }
    }

    /// What `expression` holds.
    pub(in crate::types) fn of(&self, expression: BodyExpressionId) -> OptionalValue {
        self.read(expression, &mut Vec::new())
    }

    /// What `expression` holds; `reading` are the expressions being read, so a value that reads itself ends as `Either`.
    fn read(&self, expression: BodyExpressionId, reading: &mut Vec<BodyExpressionId>) -> OptionalValue {
        let at = self.design.same_value(expression);
        if self.types[at.index()].as_ref().is_some_and(|ty| !ty.is_optional(self.design)) {
            return OptionalValue::Present;
        }
        if reading.contains(&at) {
            return OptionalValue::Either;
        }
        reading.push(at);
        let value = self.of_form(at, reading);
        reading.pop();
        value
    }

    /// What the expression `at` holds by its form.
    fn of_form(&self, at: BodyExpressionId, reading: &mut Vec<BodyExpressionId>) -> OptionalValue {
        match &self.design.expression_node(at).kind {
            BodyExpressionKind::Path(_) if self.design.input_it_forwards(at).is_some() => self.design.input_it_forwards(at).map_or(OptionalValue::Either, OptionalValue::Input),
            BodyExpressionKind::Path(path) => match self.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                _ if self.design.names_none(at) => OptionalValue::Absent,
                Some(PomResolution::Declaration(declaration)) => self.of_declaration(declaration, reading),
                _ => OptionalValue::Either,
            },
            BodyExpressionKind::Call { callee, .. } => self.of_call(*callee, reading),
            BodyExpressionKind::If { then, else_, .. } => {
                let branches = FunctionFlow::tail(self.design, then).into_iter().chain(*else_);
                self.join_all(branches.collect(), reading, else_.is_none())
            }
            BodyExpressionKind::Match { arms, .. } => self.join_all(arms.iter().map(|arm| arm.body).collect(), reading, false),
            BodyExpressionKind::Block(block) => self.join_all(FunctionFlow::tail(self.design, block).into_iter().collect(), reading, false),
            BodyExpressionKind::Literal(_) => OptionalValue::Present,
            _ => OptionalValue::Either,
        }
    }

    /// What the name of `declaration` holds: a value input is itself, a param its default, a `const` and a `let` their value.
    fn of_declaration(&self, declaration: DeclarationId, reading: &mut Vec<BodyExpressionId>) -> OptionalValue {
        let value = match &self.design.declaration_data(declaration).kind {
            DeclarationKind::Param(param) => param.default,
            DeclarationKind::Const(constant) => constant.value,
            _ => self.bindings.value_of(declaration).filter(|_| self.bindings.part_of(declaration).is_some_and(<[_]>::is_empty)),
        };
        value.map_or(OptionalValue::Either, |value| self.read(value, reading))
    }

    /// What the call of `callee` holds: `Some(..)` is present; a function holds what its body yields.
    fn of_call(&self, callee: BodyExpressionId, reading: &mut Vec<BodyExpressionId>) -> OptionalValue {
        let BodyExpressionKind::Path(path) = &self.design.expression_node(callee).kind else { return OptionalValue::Either };
        match self.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
            Some(resolution) if self.design.names_some_constructor(resolution) => OptionalValue::Present,
            Some(PomResolution::Declaration(function)) => match &self.design.declaration_data(function).kind {
                DeclarationKind::Fn(data) => data.body.as_ref().map_or(OptionalValue::Either, |body| self.join_all(FunctionFlow::yields_of_block(self.design, body), reading, false)),
                _ => OptionalValue::Either,
            },
            _ => OptionalValue::Either,
        }
    }

    /// What holds when any of `branches` may be the value: they joined; `Either` for no branch at all, and with `open` (an `if`
    /// with no `else`, which yields nothing) too.
    fn join_all(&self, branches: Vec<BodyExpressionId>, reading: &mut Vec<BodyExpressionId>, open: bool) -> OptionalValue {
        let mut values = branches.into_iter().map(|branch| self.read(branch, reading));
        let Some(first) = values.next().filter(|_| !open) else { return OptionalValue::Either };
        values.fold(first, OptionalValue::join)
    }
}
