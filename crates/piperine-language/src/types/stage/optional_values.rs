//! What an optional expression holds, read by its value and never by its spelling (§14.6.2): `None` and `Some(..)` however they
//! are passed on, through parentheses and blocks, a param (its default joined with every value a placement, template or alias
//! gives it), a `const`, a `let`, an `if`, a `match` and a function's or a method's result over the arguments of the call. The `max` of a `delay` is read this way: a delay line with no `max` is sized by `td`, so which of the two holds
//! decides the position `td` stands at.

use std::collections::BTreeMap;

use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, Design, FnParamData, PomResolution};

use crate::pom::CalleeMethod;
use crate::types::{Callee, CheckedType};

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
    /// More than one of the above, or a value no read of the design settles: decided per instance at elaboration, never read as
    /// one of the two here (§14.6.2).
    Either,
}

impl OptionalValue {
    /// What an expression that is this in one way and `other` in another holds.
    fn join(self, other: OptionalValue) -> OptionalValue {
        if self == other { self } else { OptionalValue::Either }
    }

    /// Whether the value is `None` in every reading: only then is the `td` of a `delay` it is the `max` of bounded by nothing else;
    /// a value the check cannot settle is decided per instance, where elaboration folds it (`E0452` there).
    pub(in crate::types) fn is_absent(self) -> bool {
        self == OptionalValue::Absent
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
    /// What each call resolved to: the function or method whose result is read.
    calls: ResolvedCalls<'s>,
}

/// What the calls of a check resolved to: the function a call names, and the row of the method catalogue a method call is.
#[derive(Clone, Copy)]
pub(in crate::types) struct ResolvedCalls<'s> {
    /// The function or method each call names.
    pub(in crate::types) callees: &'s BTreeMap<BodyExpressionId, Callee>,
    /// The catalogue row each method call of a core type is.
    pub(in crate::types) methods: &'s BTreeMap<BodyExpressionId, CalleeMethod>,
}

/// The arguments a function was called with: each of its parameters and the expression the caller wrote for it. The caller's own
/// arguments (when it is called in another function) stand beneath.
type CallFrames = Vec<Vec<(DeclarationId, BodyExpressionId)>>;

impl<'s> OptionalValues<'s> {
    /// A reader over `design`.
    pub(in crate::types) fn new(design: &'s Design, bindings: &'s BindingValues, types: &'s [Option<CheckedType>], calls: ResolvedCalls<'s>) -> Self {
        OptionalValues { design, bindings, types, calls }
    }

    /// What `expression` holds.
    pub(in crate::types) fn of(&self, expression: BodyExpressionId) -> OptionalValue {
        self.read(expression, &mut Vec::new(), &mut CallFrames::new())
    }

    /// What `expression` holds; `reading` are the expressions being read, so a value that reads itself ends as `Either`, and
    /// `frames` the arguments of the calls being read through.
    fn read(&self, expression: BodyExpressionId, reading: &mut Vec<BodyExpressionId>, frames: &mut CallFrames) -> OptionalValue {
        let at = self.design.same_value(expression);
        if self.types[at.index()].as_ref().is_some_and(|ty| !ty.is_optional(self.design)) {
            return OptionalValue::Present;
        }
        if reading.contains(&at) {
            return OptionalValue::Either;
        }
        reading.push(at);
        let value = self.of_form(at, reading, frames);
        reading.pop();
        value
    }

    /// What the expression `at` holds by its form.
    fn of_form(&self, at: BodyExpressionId, reading: &mut Vec<BodyExpressionId>, frames: &mut CallFrames) -> OptionalValue {
        match &self.design.expression_node(at).kind {
            BodyExpressionKind::Path(_) if self.design.input_it_forwards(at).is_some() => self.design.input_it_forwards(at).map_or(OptionalValue::Either, OptionalValue::Input),
            BodyExpressionKind::Path(path) => match self.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                _ if self.design.names_none(at) => OptionalValue::Absent,
                Some(PomResolution::Declaration(declaration)) => self.of_declaration(declaration, reading, frames),
                _ => OptionalValue::Either,
            },
            BodyExpressionKind::Call { callee, arguments, .. } => {
                let given: Vec<(Option<&str>, BodyExpressionId)> = arguments.iter().map(|argument| (argument.name.as_ref().map(|name| name.text.as_str()), argument.value)).collect();
                self.of_call(at, *callee, &given, reading, frames)
            }
            BodyExpressionKind::MethodCall { receiver, arguments, .. } => {
                let given: Vec<(Option<&str>, BodyExpressionId)> = std::iter::once((None, *receiver)).chain(arguments.iter().map(|argument| (argument.name.as_ref().map(|name| name.text.as_str()), argument.value))).collect();
                self.of_resolved(at, &given, reading, frames)
            }
            BodyExpressionKind::If { condition, then, else_ } => self.of_if(*condition, then, *else_, reading, frames),
            BodyExpressionKind::Match { scrutinee, arms } => self.of_match(*scrutinee, arms, reading, frames),
            BodyExpressionKind::Block(block) => self.join_all(FunctionFlow::tail(self.design, block).into_iter().collect(), reading, frames, false),
            BodyExpressionKind::Literal(_) => OptionalValue::Present,
            _ => OptionalValue::Either,
        }
    }

    /// What the name of `declaration` holds: a value input is itself, a parameter of a function being read through the argument
    /// the call gave it, a param its default joined with every value a placement, template or alias gives it, a `const` and a
    /// `let` their value.
    fn of_declaration(&self, declaration: DeclarationId, reading: &mut Vec<BodyExpressionId>, frames: &mut CallFrames) -> OptionalValue {
        let value = match &self.design.declaration_data(declaration).kind {
            DeclarationKind::Param(param) => return self.of_param(declaration, param.default, reading, frames),
            DeclarationKind::FnParam(_) => return self.of_argument(declaration, reading, frames),
            DeclarationKind::Const(constant) => constant.value,
            _ => self.bindings.value_of(declaration).filter(|_| self.bindings.part_of(declaration).is_some_and(<[_]>::is_empty)),
        };
        value.map_or(OptionalValue::Either, |value| self.read(value, reading, frames))
    }

    /// What the param `param` holds: its default (an optional param with none is left out), and each value given to it.
    fn of_param(&self, param: DeclarationId, default: Option<BodyExpressionId>, reading: &mut Vec<BodyExpressionId>, frames: &mut CallFrames) -> OptionalValue {
        let mut values: Vec<OptionalValue> = Vec::new();
        // the default holds only where some placement leaves the param out (or the module is a top, placed nowhere)
        if self.bindings.holds_default(param, self.design.declaration_data(param).parent) {
            values.push(default.map_or(OptionalValue::Absent, |default| self.read(default, reading, frames)));
        }
        // a value a placement gives is written in the placer, outside every call being read
        values.extend(self.bindings.given_to(param).iter().map(|given| self.read(*given, reading, &mut CallFrames::new())));
        values.into_iter().reduce(OptionalValue::join).unwrap_or(OptionalValue::Either)
    }

    /// What the parameter `parameter` of the function being read through holds: the argument its call wrote, read in the frame of
    /// the caller. `Either` for a parameter no call being read gave a value.
    fn of_argument(&self, parameter: DeclarationId, reading: &mut Vec<BodyExpressionId>, frames: &mut CallFrames) -> OptionalValue {
        let Some(top) = frames.pop() else { return OptionalValue::Either };
        let value = top.iter().find(|(held, _)| *held == parameter).map_or(OptionalValue::Either, |(_, argument)| self.read(*argument, reading, frames));
        frames.push(top);
        value
    }

    /// What the call `call` of `callee` holds: `Some(..)` is present; a function holds what its body yields over its arguments.
    fn of_call(&self, call: BodyExpressionId, callee: BodyExpressionId, given: &[(Option<&str>, BodyExpressionId)], reading: &mut Vec<BodyExpressionId>, frames: &mut CallFrames) -> OptionalValue {
        if let BodyExpressionKind::Path(path) = &self.design.expression_node(callee).kind
            && self.design.path_node(*path).segments.last().is_some_and(|segment| self.design.names_some_constructor(segment.resolution))
        {
            return OptionalValue::Present;
        }
        self.of_resolved(call, given, reading, frames)
    }

    /// What the call or method call `call` holds, by the function it resolved to read over `given`, its arguments (a method's
    /// receiver first).
    fn of_resolved(&self, call: BodyExpressionId, given: &[(Option<&str>, BodyExpressionId)], reading: &mut Vec<BodyExpressionId>, frames: &mut CallFrames) -> OptionalValue {
        if let Some(CalleeMethod::Or) = self.calls.methods.get(&call) {
            return self.of_or(given, reading, frames);
        }
        let Some(Callee::Function(function) | Callee::Method(function)) = self.calls.callees.get(&call) else { return OptionalValue::Either };
        let DeclarationKind::Fn(data) = &self.design.declaration_data(*function).kind else { return OptionalValue::Either };
        let Some(body) = data.body.as_ref() else { return OptionalValue::Either };
        let parameters: Vec<DeclarationId> = self.design.declaration_data(*function).children.iter().copied().filter(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::FnParam(FnParamData::SelfValue | FnParamData::Named { .. }))).collect();
        let mut frame = Vec::new();
        for (position, (name, value)) in given.iter().enumerate() {
            let named = name.and_then(|name| parameters.iter().find(|parameter| self.design.declaration_data(**parameter).name.as_ref().is_some_and(|written| written.text == name)));
            let Some(parameter) = named.or_else(|| parameters.get(position)) else { return OptionalValue::Either };
            frame.push((*parameter, *value));
        }
        frames.push(frame);
        let value = self.join_all(FunctionFlow::yields_of_block(self.design, body), reading, frames, false);
        frames.pop();
        value
    }

    /// What `receiver.or(other)` holds: the receiver where it is given, `other` where it is left out.
    fn of_or(&self, given: &[(Option<&str>, BodyExpressionId)], reading: &mut Vec<BodyExpressionId>, frames: &mut CallFrames) -> OptionalValue {
        let [(_, receiver), (_, other)] = given else { return OptionalValue::Either };
        match self.read(*receiver, reading, frames) {
            OptionalValue::Present => OptionalValue::Present,
            OptionalValue::Absent => self.read(*other, reading, frames),
            _ => OptionalValue::Either,
        }
    }

    /// What an `if` holds: the branch its condition selects when that is a `let` over a value this reads, else the two joined.
    fn of_if(&self, condition: BodyExpressionId, then: &crate::pom::BlockNode, else_: Option<BodyExpressionId>, reading: &mut Vec<BodyExpressionId>, frames: &mut CallFrames) -> OptionalValue {
        let then_value = FunctionFlow::tail(self.design, then);
        if let BodyExpressionKind::Let { pattern, expression } = &self.design.expression_node(self.design.same_value(condition)).kind {
            match self.read(*expression, reading, frames) {
                OptionalValue::Present if self.design.pattern_admits(*pattern, true) == Some(true) => return then_value.map_or(OptionalValue::Either, |value| self.read(value, reading, frames)),
                OptionalValue::Absent if self.design.pattern_admits(*pattern, false) == Some(false) => return else_.map_or(OptionalValue::Either, |value| self.read(value, reading, frames)),
                _ => {}
            }
        }
        self.join_all(then_value.into_iter().chain(else_).collect(), reading, frames, else_.is_none())
    }

    /// What a `match` holds: the first arm that admits the scrutinee when it is read as given or left out, else every arm joined.
    fn of_match(&self, scrutinee: BodyExpressionId, arms: &[crate::pom::BodyArm], reading: &mut Vec<BodyExpressionId>, frames: &mut CallFrames) -> OptionalValue {
        let present = match self.read(scrutinee, reading, frames) {
            OptionalValue::Present => Some(true),
            OptionalValue::Absent => Some(false),
            _ => None,
        };
        if let Some(present) = present
            && arms.iter().all(|arm| arm.guard.is_none())
            && let Some(arm) = arms.iter().find(|arm| self.design.pattern_admits(arm.pattern, present) != Some(false))
            && self.design.pattern_admits(arm.pattern, present) == Some(true)
        {
            return self.read(arm.body, reading, frames);
        }
        self.join_all(arms.iter().map(|arm| arm.body).collect(), reading, frames, false)
    }

    /// What holds when any of `branches` may be the value: they joined; `Either` for no branch at all, and with `open` (an `if`
    /// with no `else`, which yields nothing) too.
    fn join_all(&self, branches: Vec<BodyExpressionId>, reading: &mut Vec<BodyExpressionId>, frames: &mut CallFrames, open: bool) -> OptionalValue {
        let mut values = branches.into_iter().map(|branch| self.read(branch, reading, frames));
        let Some(first) = values.next().filter(|_| !open) else { return OptionalValue::Either };
        values.fold(first, OptionalValue::join)
    }
}
