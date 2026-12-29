//! What a function reads, for a selector that reads params through a call (Part IV §11 rule 3): whether its body reads nothing but its
//! arguments, and which parts of each argument it reads.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use piperine_ir::TypeConstant;

use super::chosen_arms::ParamDecisions;
use crate::elaboration::constants::Bindings;
use crate::pom::{BlockNode, BodyArm, BodyExpressionId, BodyExpressionKind, BodyStatementKind, DeclarationId, DeclarationKind, Design};
use crate::types::{Callee, Types};

/// One step from a value to a part of it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ReadStep {
    /// The field of this name.
    Field(String),
    /// Which variant an enum holds, and nothing the variant carries (§8.1.2): the last step of a part.
    Variant,
}

/// The parts of one argument a function reads, each by the steps that lead to it, outermost first; the empty one is the
/// whole.
type PartsRead = Rc<BTreeSet<Vec<ReadStep>>>;

/// What the functions a reader met read of their arguments, each found once.
pub(crate) struct FunctionReads<'a, 'd> {
    design: &'d Design,
    types: &'a Types<'d>,
    /// Whether each function asked about reads nothing but its arguments.
    pure_functions: RefCell<BTreeMap<DeclarationId, bool>>,
    /// The parts of the argument at a position that each pure function asked about reads; the whole while the answer is being found.
    parts: RefCell<BTreeMap<(DeclarationId, usize), PartsRead>>,
}

impl<'a, 'd> FunctionReads<'a, 'd> {
    /// What the functions of `design`, checked as `types`, read.
    pub(crate) fn new(design: &'d Design, types: &'a Types<'d>) -> Self {
        FunctionReads { design, types, pure_functions: RefCell::default(), parts: RefCell::default() }
    }

    /// The function (or the method) the call `call` runs, when its body reads nothing but its arguments.
    pub(crate) fn pure_callee(&self, call: BodyExpressionId) -> Option<DeclarationId> {
        match self.types.callee(call) {
            Some(Callee::Function(function) | Callee::Method(function)) if self.pure_function(function) => Some(function),
            _ => None,
        }
    }

    /// The parts of its argument at `position`, the receiver of a method the first, that the pure function `function` reads: what each
    /// read of the parameter in its body takes, through the calls it is handed on to.
    pub(crate) fn parts_read(&self, function: DeclarationId, position: usize) -> PartsRead {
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

    /// The parts of each argument the pure function `function` reads where its arguments hold the constants `arguments` (the receiver
    /// of a method the first; `None` for one with no constant): of an `if` or a `match` they decide, the chosen arm alone, and of
    /// a `let` of the body, what the reads of its name take.
    pub(super) fn parts_chosen(&self, function: DeclarationId, arguments: &[Option<TypeConstant>], decisions: &dyn ParamDecisions) -> Vec<PartsRead> {
        self.chosen_within(function, arguments, decisions, &mut ChosenCalls::default())
    }

    /// [`Self::parts_chosen`] within the walk `calls`: a function that calls itself reads what every arm reads, and a call
    /// already walked with the same constants is not walked again.
    fn chosen_within(&self, function: DeclarationId, arguments: &[Option<TypeConstant>], decisions: &dyn ParamDecisions, calls: &mut ChosenCalls) -> Vec<PartsRead> {
        if let Some(known) = calls.known(function, arguments) {
            return known;
        }
        let parameters: Vec<DeclarationId> = self.design.declaration_data(function).children.iter().copied().filter(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).collect();
        let body = match &self.design.declaration_data(function).kind {
            DeclarationKind::Fn(data) if !calls.open.contains(&function) => data.body.as_ref(),
            _ => None,
        };
        let Some(body) = body else {
            calls.recursions += 1;
            return (0..arguments.len()).map(|position| self.parts_read(function, position)).collect();
        };
        let mut bindings = Bindings::new();
        for (parameter, value) in parameters.iter().zip(arguments) {
            if let Some(value) = value {
                bindings.bind(*parameter, *value);
            }
        }
        let recursions = calls.recursions;
        calls.open.push(function);
        let mut walk = ChosenWalk { functions: self, decisions, bindings, found: vec![BTreeSet::new(); arguments.len()], parameters, visited: BTreeSet::new(), calls };
        walk.block(body, &[]);
        let found: Vec<PartsRead> = walk.found.into_iter().map(Rc::new).collect();
        calls.open.pop();
        // a walk cut short somewhere below depends on the functions it came through
        if calls.recursions == recursions {
            calls.known.entry(function).or_default().push((arguments.to_vec(), found.clone()));
        }
        found
    }

    /// The parts of a parameter that the expression around `name`, a read of it, takes.
    fn parts_read_at(&self, name: BodyExpressionId) -> Vec<Vec<ReadStep>> {
        let (mut at, mut part) = (name, Vec::new());
        while let Some(around) = self.design.parent_expression(at) {
            match &self.design.expression_node(around).kind {
                BodyExpressionKind::Parenthesized(_) => {}
                BodyExpressionKind::Field { name, .. } => part.push(ReadStep::Field(name.text.clone())),
                BodyExpressionKind::Match { scrutinee, arms } if *scrutinee == at && self.matches_the_variant_alone(arms) => {
                    part.push(ReadStep::Variant);
                    break;
                }
                BodyExpressionKind::Let { pattern, expression } if *expression == at && self.design.reads_the_variant_alone(*pattern) => {
                    part.push(ReadStep::Variant);
                    break;
                }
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

    /// Whether no pattern of `arms` reads more than which variant the matched value holds. A guard reads by itself.
    pub(crate) fn matches_the_variant_alone(&self, arms: &[BodyArm]) -> bool {
        arms.iter().all(|arm| self.design.reads_the_variant_alone(arm.pattern))
    }

    /// The part of a matched value the patterns of `arms` read.
    pub(crate) fn scrutinee_part(&self, arms: &[BodyArm]) -> Vec<ReadStep> {
        if self.matches_the_variant_alone(arms) { vec![ReadStep::Variant] } else { Vec::new() }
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

/// The calls of one [`FunctionReads::parts_chosen`] walk.
#[derive(Default)]
struct ChosenCalls {
    /// The functions the walk came through.
    open: Vec<DeclarationId>,
    /// The calls walked whole: the constants of the arguments and the parts read of each.
    known: BTreeMap<DeclarationId, Vec<(Vec<Option<TypeConstant>>, Vec<PartsRead>)>>,
    /// The bodies left unwalked (a recursion, a function with no body).
    recursions: usize,
}

impl ChosenCalls {
    /// What the call of `function` with the constants `arguments` was found to read.
    fn known(&self, function: DeclarationId, arguments: &[Option<TypeConstant>]) -> Option<Vec<PartsRead>> {
        self.known.get(&function)?.iter().find(|(seen, _)| seen == arguments).map(|(_, parts)| parts.clone())
    }
}

/// One walk of a function body over the arms its arguments choose.
struct ChosenWalk<'w, 'a, 'd> {
    functions: &'w FunctionReads<'a, 'd>,
    decisions: &'w dyn ParamDecisions,
    /// The parameters that hold a constant.
    bindings: Bindings,
    parameters: Vec<DeclarationId>,
    /// The parts read of the parameter at each position.
    found: Vec<BTreeSet<Vec<ReadStep>>>,
    /// The parts of each `let` of the body walked so far.
    visited: BTreeSet<(DeclarationId, Vec<ReadStep>)>,
    /// The calls of the walk this body is part of.
    calls: &'w mut ChosenCalls,
}

impl ChosenWalk<'_, '_, '_> {
    /// Walks the statements of `block`, whose value is read as `part`: a `let` is walked where its name is read.
    fn block(&mut self, block: &BlockNode, part: &[ReadStep]) {
        let design = self.functions.design;
        for statement in &block.statements {
            match &design.statement_node(*statement).kind {
                BodyStatementKind::Let { else_: None, .. } => {}
                BodyStatementKind::Expression { expression, semi: false } => self.expression(*expression, part),
                _ => {
                    for child in crate::pom::BodyWalk::new(design).statement_children(*statement) {
                        self.expression(child, &[]);
                    }
                }
            }
        }
    }

    /// Walks `expression`, of whose value `part` is read.
    fn expression(&mut self, expression: BodyExpressionId, part: &[ReadStep]) {
        crate::stack::Stack::deep(|| self.walk(expression, part));
    }

    /// [`Self::expression`] on the stack it runs on.
    fn walk(&mut self, expression: BodyExpressionId, part: &[ReadStep]) {
        let design = self.functions.design;
        match &design.expression_node(expression).kind {
            BodyExpressionKind::Path(_) => self.name(expression, part),
            BodyExpressionKind::Parenthesized(inner) => self.expression(*inner, part),
            BodyExpressionKind::Field { expression: whole, name, .. } => {
                let read: Vec<ReadStep> = std::iter::once(ReadStep::Field(name.text.clone())).chain(part.iter().cloned()).collect();
                self.expression(*whole, &read);
            }
            BodyExpressionKind::Block(block) => self.block(block, part),
            BodyExpressionKind::If { condition, then, else_ } => {
                self.expression(*condition, &[]);
                let holds = self.decisions.holds(*condition, &self.bindings);
                if holds != Some(false) {
                    self.block(then, part);
                }
                if holds != Some(true)
                    && let Some(other) = else_
                {
                    self.expression(*other, part);
                }
            }
            BodyExpressionKind::Match { scrutinee, arms } => {
                let matched = self.functions.scrutinee_part(arms);
                self.expression(*scrutinee, &matched);
                let taken = self.decisions.taken(*scrutinee, arms, &self.bindings);
                for (position, arm) in arms.iter().enumerate().filter(|(position, _)| taken.is_none_or(|taken| *position <= taken)) {
                    if let Some(guard) = arm.guard {
                        self.expression(guard, &[]);
                    }
                    if taken.is_none_or(|taken| position == taken) {
                        self.expression(arm.body, part);
                    }
                }
            }
            BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. } if let Some(function) = self.functions.pure_callee(expression) => {
                let operands = design.called_operands(expression);
                let values: Vec<Option<TypeConstant>> = operands.iter().map(|operand| self.decisions.value(*operand, &self.bindings)).collect();
                let parts = self.functions.chosen_within(function, &values, self.decisions, self.calls);
                for (operand, parts) in operands.into_iter().zip(parts) {
                    for read in parts.iter() {
                        self.expression(operand, read);
                    }
                }
            }
            kind => {
                for child in crate::pom::BodyWalk::new(design).expression_children(kind) {
                    self.expression(child, &[]);
                }
            }
        }
    }

    /// Walks the read of the name `expression`: a parameter is read, a `let` of the body is walked through to what it is made of.
    fn name(&mut self, expression: BodyExpressionId, part: &[ReadStep]) {
        let design = self.functions.design;
        let Some(declaration) = design.path_declaration(expression) else { return };
        if let Some(position) = self.parameters.iter().position(|parameter| *parameter == declaration) {
            if let Some(found) = self.found.get_mut(position) {
                found.insert(part.to_vec());
            }
            return;
        }
        let Some(statement) = design.let_statement(declaration) else { return };
        let BodyStatementKind::Let { initial_value: Some(value), .. } = design.statement_node(statement).kind else { return };
        // a name a pattern takes out of the value reads the whole of it
        let part = if design.single_name_let(statement).is_some() { part } else { &[] };
        if self.visited.insert((declaration, part.to_vec())) {
            self.expression(value, part);
        }
    }
}
