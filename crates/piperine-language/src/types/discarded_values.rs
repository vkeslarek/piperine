//! A statement of an `analog` block that computes a value and throws it away is refused (`E0404`, Part IV §10 rule 8): it is
//! most often a contribution written with `==`. A statement stands when its value is `()` or `!` (or an `Event`, which places
//! what gives it, §13 rule 10), when it leaves the block early (`?`), when it is an operation that can fault (an index, an
//! integer division, a shift: §1 rule 11 has it run whether or not anything reads it), or when it is a call that does
//! something: it writes a record, bounds the step, faults or places a module, itself or through what it calls. Of
//! the methods the core runs, `unwrap`, `clamp`, `rem_euclid` and `div_euclid` fault.

use std::collections::BTreeSet;

use crate::msl::ast::BinaryOperator;
use crate::pom::{BlockNode, BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, BodyWalk, CallClass, DeclarationId, DeclarationKind, LanguageItem, CalleeMethod, PomResolution};

use super::check::Checker;
use super::{Callee, CheckedType};

/// The judge of the values the statements of one typed `analog` block discard.
pub(in crate::types) struct DiscardedValues<'c, 'd> {
    /// The check whose types are read and whose diagnostics take the findings.
    checker: &'c mut Checker<'d>,
}

impl<'c, 'd> DiscardedValues<'c, 'd> {
    /// A judge over `checker`, which has typed the block it is given.
    pub(in crate::types) fn new(checker: &'c mut Checker<'d>) -> Self {
        DiscardedValues { checker }
    }

    /// Judges every `analog` block typed, once what they call is typed too.
    pub(in crate::types) fn judge_blocks(&mut self) {
        for behavior in self.checker.state.analog.take_blocks() {
            let design = self.checker.state.design;
            if let DeclarationKind::Behavior(block) = &design.declaration_data(behavior).kind {
                self.judge(&block.body);
            }
        }
    }

    /// Judges `body`, the body of an `analog` block, which yields nothing: its last statement too is discarded.
    pub(in crate::types) fn judge(&mut self, body: &[BodyStatementId]) {
        self.statements(body);
        if let Some(last) = body.last()
            && let BodyStatementKind::Expression { expression, semi: false } = self.checker.state.design.statement_node(*last).kind
        {
            self.discarded(expression);
        }
    }

    /// The statements of `block` and of the blocks written in them.
    fn statements(&mut self, statements: &[BodyStatementId]) {
        for (index, statement) in statements.iter().enumerate() {
            self.statement(*statement, index + 1 == statements.len());
        }
    }

    /// `statement`, the last of its block when `last`: a tail is the value of its block, judged where the block is discarded.
    fn statement(&mut self, statement: BodyStatementId, last: bool) {
        let design = self.checker.state.design;
        let node = design.statement_node(statement);
        if let BodyStatementKind::Expression { expression, semi } = node.kind
            && (semi || !last)
        {
            self.discarded(expression);
        }
        for expression in BodyWalk::new(design).statement_own_expressions(statement) {
            self.blocks_in(expression);
        }
        if let BodyStatementKind::Let { else_: Some(otherwise), .. } = &node.kind {
            self.statements(&otherwise.statements);
        }
    }

    /// The blocks written in `expression`, those of a closure left to the function it is.
    fn blocks_in(&mut self, expression: BodyExpressionId) {
        crate::stack::Stack::deep(|| {
            let design = self.checker.state.design;
            let kind = &design.expression_node(expression).kind;
            match kind {
                BodyExpressionKind::Closure { .. } => {}
                BodyExpressionKind::Block(body) | BodyExpressionKind::Loop { body } => self.statements(&body.statements),
                BodyExpressionKind::While { condition: head, body } | BodyExpressionKind::For { iter: head, body, .. } => {
                    self.blocks_in(*head);
                    self.statements(&body.statements);
                }
                BodyExpressionKind::If { condition, then, else_ } => {
                    self.blocks_in(*condition);
                    self.statements(&then.statements);
                    if let Some(otherwise) = else_ {
                        self.blocks_in(*otherwise);
                    }
                }
                kind => {
                    for child in BodyWalk::new(design).expression_children(kind) {
                        self.blocks_in(child);
                    }
                }
            }
        })
    }

    /// Judges `expression`, whose value nothing reads: through the forms that give the value of a part, to the parts.
    fn discarded(&mut self, expression: BodyExpressionId) {
        crate::stack::Stack::deep(|| {
            let design = self.checker.state.design;
            match &design.expression_node(expression).kind {
                BodyExpressionKind::Parenthesized(inner) => self.discarded(*inner),
                BodyExpressionKind::Block(body) => self.tail(body),
                BodyExpressionKind::If { then, else_, .. } => {
                    self.tail(then);
                    if let Some(otherwise) = else_ {
                        self.discarded(*otherwise);
                    }
                }
                BodyExpressionKind::Match { arms, .. } => {
                    for arm in arms {
                        self.discarded(arm.body);
                    }
                }
                // the value of a `loop` is its `break`s', which leave it
                BodyExpressionKind::While { .. } | BodyExpressionKind::For { .. } | BodyExpressionKind::Loop { .. } | BodyExpressionKind::Try(_) | BodyExpressionKind::Assign { .. } | BodyExpressionKind::Error => {}
                _ => self.value(expression),
            }
        })
    }

    /// The value of `block`, discarded with it.
    fn tail(&mut self, block: &BlockNode) {
        if let Some(last) = block.statements.last()
            && let BodyStatementKind::Expression { expression, semi: false } = self.checker.state.design.statement_node(*last).kind
        {
            self.discarded(expression);
        }
    }

    /// `E0404` at `expression`, a value nothing reads, unless it is no value or computing it does something.
    fn value(&mut self, expression: BodyExpressionId) {
        let typed = self.checker.state.result.expressions.get(expression.index()).and_then(Option::as_ref);
        if matches!(typed, None | Some(CheckedType::Unit | CheckedType::Never | CheckedType::Event)) || self.can_fault(expression) || self.does_something(expression) {
            return;
        }
        let node = self.checker.state.design.expression_node(expression);
        let span = node.span;
        let comparison = matches!(node.kind, BodyExpressionKind::Binary { op: BinaryOperator::Eq, .. });
        let help = if comparison { "`==` compares; to contribute to a branch, write `+>` in its place" } else { "to contribute to a branch, write `v(..) +> ..` or `i(..) +> ..`; to drop a value on purpose, write `let _ = ..;`" };
        let file = self.checker.file_of_expression(expression);
        let message = "this statement computes a value that nothing reads (§10 rule 8)".to_string();
        self.checker.report(file, crate::msl::Diagnostic::new("E0404", message, span, "a value thrown away").with_help(help));
    }

    /// Whether the operation `expression` itself can fault (§1 rule 11): an index, an integer division or remainder, a shift.
    fn can_fault(&self, expression: BodyExpressionId) -> bool {
        match &self.checker.state.design.expression_node(expression).kind {
            BodyExpressionKind::Index { .. } => true,
            BodyExpressionKind::Binary { op: BinaryOperator::Div | BinaryOperator::Rem, .. } => self.checker.state.result.expressions.get(expression.index()).and_then(Option::as_ref).is_some_and(CheckedType::is_integer),
            BodyExpressionKind::Binary { op: BinaryOperator::Shl | BinaryOperator::Shr, .. } => true,
            _ => false,
        }
    }

    /// Whether the call `call` does something beyond giving a value. A function value whose source is not known here is
    /// taken to.
    fn does_something(&self, call: BodyExpressionId) -> bool {
        let design = self.checker.state.design;
        if !matches!(design.expression_node(call).kind, BodyExpressionKind::Call { .. } | BodyExpressionKind::MethodCall { .. }) {
            return false;
        }
        let walk = BodyWalk::new(design);
        let mut pending = vec![call];
        let mut followed = BTreeSet::new();
        while let Some(root) = pending.pop() {
            let mut inside = Vec::new();
            walk.descendants_depth_first(root, &mut inside);
            for expression in inside {
                if self.acts(expression) || self.can_fault(expression) {
                    return true;
                }
                for declaration in self.run_by(expression) {
                    if !followed.insert(declaration) {
                        continue;
                    }
                    match &design.declaration_data(declaration).kind {
                        DeclarationKind::Fn(function) => match &function.body {
                            Some(body) => pending.extend(walk.block_expressions(body)),
                            // a method of a trait with no body runs the one an `impl` writes; what an intrinsic does, `acts` says
                            None if function.abi.is_none() => return true,
                            None => {}
                        },
                        DeclarationKind::Let(bound) => pending.push(bound.value),
                        // a parameter or a binding of a pattern holds a function no one here sees
                        _ => return true,
                    }
                }
            }
        }
        false
    }

    /// Whether `expression` itself does something: it writes a record, bounds the step, faults or places a module.
    fn acts(&self, expression: BodyExpressionId) -> bool {
        // the methods the core runs whose documentation says they panic (§1 rule 11): they have no body to read
        if matches!(self.checker.state.result.method(expression), Some(CalleeMethod::Unwrap | CalleeMethod::Clamp | CalleeMethod::RemEuclid | CalleeMethod::DivEuclid)) {
            return true;
        }
        if matches!(self.checker.state.design.expression_node(expression).kind, BodyExpressionKind::Call { class: CallClass::Instance { .. }, .. }) || self.checker.state.result.is_typed_placement(expression) {
            return true;
        }
        let item = match self.checker.state.result.callee(expression) {
            // the implementation a bound reaches is the instance's
            Some(Callee::Bound { .. } | Callee::Module(_)) => return true,
            Some(Callee::Core(item)) => Some(item),
            Some(Callee::Function(function) | Callee::Method(function)) => self.checker.state.design.language_items().item(function),
            None => None,
        };
        item.is_some_and(|item| item.writes_record() || matches!(item, LanguageItem::BoundStep | LanguageItem::Panic))
    }

    /// The declarations whose code `expression` may run: the function or method it calls, and the function or the `let` of a
    /// function value it names.
    fn run_by(&self, expression: BodyExpressionId) -> Vec<DeclarationId> {
        let design = self.checker.state.design;
        let mut found = Vec::new();
        if let Some(Callee::Function(function) | Callee::Method(function)) = self.checker.state.result.callee(expression) {
            found.push(function);
        }
        let node = &design.expression_node(expression).kind;
        if let BodyExpressionKind::Path(path) = node
            && let Some(PomResolution::Declaration(named)) = design.path_node(*path).segments.last().map(|segment| segment.resolution)
        {
            let called_value = matches!(self.checker.state.result.expressions.get(expression.index()), Some(Some(CheckedType::Fn(..))));
            if matches!(design.declaration_data(named).kind, DeclarationKind::Fn(_)) || called_value {
                found.push(named);
            }
        }
        found
    }
}
