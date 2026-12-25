//! What a function reads, for a selector that reads params through a call (Part IV §11 rule 3): whether its body reads nothing but its
//! arguments, and which parts of each argument it reads.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, Design};
use crate::types::{Callee, Types};

/// The parts of one argument a function reads, each by the names of the fields that lead to it, outermost first; the empty one is the
/// whole.
type PartsRead = Rc<BTreeSet<Vec<String>>>;

/// What the functions a reader met read of their arguments, each found once.
pub(super) struct FunctionReads<'a, 'd> {
    design: &'d Design,
    types: &'a Types<'d>,
    /// Whether each function asked about reads nothing but its arguments.
    pure_functions: RefCell<BTreeMap<DeclarationId, bool>>,
    /// The parts of the argument at a position that each pure function asked about reads; the whole while the answer is being found.
    parts: RefCell<BTreeMap<(DeclarationId, usize), PartsRead>>,
}

impl<'a, 'd> FunctionReads<'a, 'd> {
    /// What the functions of `design`, checked as `types`, read.
    pub(super) fn new(design: &'d Design, types: &'a Types<'d>) -> Self {
        FunctionReads { design, types, pure_functions: RefCell::default(), parts: RefCell::default() }
    }

    /// The function (or the method) the call `call` runs, when its body reads nothing but its arguments.
    pub(super) fn pure_callee(&self, call: BodyExpressionId) -> Option<DeclarationId> {
        match self.types.callee(call) {
            Some(Callee::Function(function) | Callee::Method(function)) if self.pure_function(function) => Some(function),
            _ => None,
        }
    }

    /// The parts of its argument at `position`, the receiver of a method the first, that the pure function `function` reads: what each
    /// read of the parameter in its body takes, through the calls it is handed on to.
    pub(super) fn parts_read(&self, function: DeclarationId, position: usize) -> PartsRead {
        if let Some(known) = self.parts.borrow().get(&(function, position)) {
            return Rc::clone(known);
        }
        // a function that hands the parameter on to itself reads the whole of what it hands on
        self.parts.borrow_mut().insert((function, position), Rc::new(BTreeSet::from([Vec::new()])));
        let parameter = self.design.declaration_data(function).children.iter().copied().filter(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).nth(position);
        let read = match parameter {
            Some(parameter) => self.body_expressions(function).into_iter().filter(|expression| self.design.path_declaration(*expression) == Some(parameter)).flat_map(|name| self.parts_read_at(name)).collect(),
            None => BTreeSet::from([Vec::new()]),
        };
        let read = Rc::new(read);
        self.parts.borrow_mut().insert((function, position), Rc::clone(&read));
        read
    }

    /// The parts of a parameter that the expression around `name`, a read of it, takes.
    fn parts_read_at(&self, name: BodyExpressionId) -> Vec<Vec<String>> {
        let (mut at, mut part) = (name, Vec::new());
        while let Some(around) = self.design.parent_expression(at) {
            match &self.design.expression_node(around).kind {
                BodyExpressionKind::Parenthesized(_) => {}
                BodyExpressionKind::Field { name, .. } => part.push(name.text.clone()),
                BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } => {
                    let handed_on = self.pure_callee(around).zip(self.design.called_operands(around).iter().position(|operand| *operand == at));
                    let Some((function, position)) = handed_on else { break };
                    return self.parts_read(function, position).iter().map(|inner| part.iter().chain(inner).cloned().collect()).collect();
                }
                _ => break,
            }
            at = around;
        }
        vec![part]
    }

    /// Every expression of the body of `function`; none for a function with no body.
    fn body_expressions(&self, function: DeclarationId) -> Vec<BodyExpressionId> {
        let mut expressions = Vec::new();
        if let DeclarationKind::Fn(data) = &self.design.declaration_data(function).kind
            && let Some(body) = &data.body
        {
            let walk = crate::pom::BodyWalk::new(self.design);
            for expression in walk.block_expressions(body) {
                walk.descendants_depth_first(expression, &mut expressions);
            }
        }
        expressions
    }

    /// Whether the body of the function `function` reads nothing but its arguments: it calls no core function (a probe, the
    /// environment, `now()`), no module and no function value, and every function it calls is pure as well, the one an
    /// operator of a written `impl` runs included. The functions it reaches are each looked at once, a recursion included.
    fn pure_function(&self, function: DeclarationId) -> bool {
        if let Some(known) = self.pure_functions.borrow().get(&function) {
            return *known;
        }
        let mut reached = BTreeSet::new();
        let mut pending = vec![function];
        let mut pure = true;
        while pure && let Some(next) = pending.pop() {
            if reached.insert(next) {
                pure = self.body_reads_arguments_alone(next, &mut pending);
            }
        }
        self.pure_functions.borrow_mut().insert(function, pure);
        pure
    }

    /// Whether the body of `function` itself reads nothing but its arguments, the functions it calls added to `called`. A
    /// function with no body (`extern`, `intrinsic`) is not.
    fn body_reads_arguments_alone(&self, function: DeclarationId, called: &mut Vec<DeclarationId>) -> bool {
        let DeclarationKind::Fn(data) = &self.design.declaration_data(function).kind else { return false };
        data.body.is_some() && self.body_expressions(function).into_iter().all(|expression| self.pure_expression(expression, called))
    }

    /// Whether the expression `expression` of a function body reads nothing but the function's arguments: a call in it is
    /// a catalogue method or a call of a pure function, and an operator a `impl` gives is the call of its function.
    fn pure_expression(&self, expression: BodyExpressionId, called: &mut Vec<DeclarationId>) -> bool {
        match &self.design.expression_node(expression).kind {
            BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } if self.types.method(expression).is_some() => true,
            BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } => match self.types.callee(expression) {
                Some(Callee::Function(function) | Callee::Method(function)) => {
                    called.push(function);
                    true
                }
                _ => false,
            },
            // every other expression with a callee is an operator that runs a function (§3.7.8)
            _ => match self.types.callee(expression) {
                Some(Callee::Function(function) | Callee::Method(function) | Callee::Bound { item: function }) => self.pure_operator(function, called),
                Some(Callee::Core(_) | Callee::Module(_)) => false,
                None => true,
            },
        }
    }

    /// Whether the operator that runs `function` reads nothing but its operands: an `impl`'s function with a body is judged
    /// by it, an `extern "intrinsic"` one is the engine's operator, and a trait's own declaration (a derive, or a call
    /// through a bound) is pure when every written `impl` of it is.
    fn pure_operator(&self, function: DeclarationId, called: &mut Vec<DeclarationId>) -> bool {
        let DeclarationKind::Fn(data) = &self.design.declaration_data(function).kind else { return false };
        if data.is_intrinsic() {
            return true;
        }
        if data.body.is_some() {
            called.push(function);
            return true;
        }
        let written = self.types.implementations_of(function);
        written.into_iter().filter(|own| *own != function).all(|own| self.pure_operator(own, called))
    }
}
