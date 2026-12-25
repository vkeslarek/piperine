//! The operands of an expression: the subexpressions that run whenever it does, before it gives its value (§1.5.18), and
//! whether one of them never gives a value (§1.5.16); and what a name, a pair of parentheses and the tail of a block stand for.

use std::collections::BTreeMap;

use super::body::{BlockNode, BodyExpressionKind, BodyStatementKind};
use super::ids::{BodyExpressionId, BodyStatementId, DeclarationId, PathId};
use super::{BinaryOperator, BodyWalk, DeclarationKind, Design, PomResolution};
use crate::stack::Stack;

impl Design {
    /// What `path` names: what its last segment resolved to.
    pub(crate) fn path_resolution(&self, path: PathId) -> PomResolution {
        self.path_node(path).segments.last().map_or(PomResolution::Unresolved, |segment| segment.resolution)
    }

    /// Whether a definition or a commit of the design writes a place rooted at `declaration`.
    pub(crate) fn is_written(&self, declaration: DeclarationId) -> bool {
        !self.index().writers(declaration).is_empty()
    }

    /// The declaration the path `expression` itself is, `None` for any other expression, a name in parentheses among them: what a
    /// walk over every expression asks, so a name in parentheses is read once.
    pub(crate) fn path_declaration(&self, expression: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.expression_node(expression).kind else { return None };
        self.path_resolution(*path).declaration()
    }

    /// The items of `module` by name. A name declared twice is the item the walk meets first: the items of the module in order,
    /// then those of its generation blocks, the last block first.
    pub(crate) fn items_by_name(&self, module: DeclarationId) -> BTreeMap<String, DeclarationId> {
        let mut named = BTreeMap::new();
        let mut pending = vec![module];
        while let Some(at) = pending.pop() {
            for child in &self.declaration_data(at).children {
                let data = self.declaration_data(*child);
                match &data.kind {
                    DeclarationKind::Port(_) | DeclarationKind::Param(_) | DeclarationKind::Signal(_) => {
                        if let Some(name) = &data.name {
                            named.entry(name.text.clone()).or_insert(*child);
                        }
                    }
                    DeclarationKind::Let(_) => {
                        for binding in &data.children {
                            if let Some(name) = &self.declaration_data(*binding).name {
                                named.entry(name.text.clone()).or_insert(*binding);
                            }
                        }
                    }
                    DeclarationKind::Generation(_) => pending.push(*child),
                    _ => {}
                }
            }
        }
        named
    }

    /// The declaration the path or the field read `expression` itself is: [`Design::path_declaration`], or the item of an instance.
    pub(crate) fn name_or_item(&self, expression: BodyExpressionId) -> Option<DeclarationId> {
        match &self.expression_node(expression).kind {
            BodyExpressionKind::Field { resolution, .. } => resolution.declaration(),
            _ => self.path_declaration(expression),
        }
    }

    /// What the name `expression`, in parentheses or not, resolved to; `Unresolved` for an expression that is no name.
    pub(crate) fn resolution_named_by(&self, expression: BodyExpressionId) -> PomResolution {
        match &self.expression_node(self.inside_parentheses(expression)).kind {
            BodyExpressionKind::Path(path) => self.path_resolution(*path),
            _ => PomResolution::Unresolved,
        }
    }

    /// The declaration the name `expression`, in parentheses or not, stands for (`f` and `(f)`); `None` for an expression that is
    /// no name of one.
    pub(crate) fn named_by(&self, expression: BodyExpressionId) -> Option<DeclarationId> {
        self.resolution_named_by(expression).declaration()
    }

    /// The values of the arguments of the call `call`, in the order written; none for any other expression.
    pub(crate) fn written_arguments(&self, call: BodyExpressionId) -> Vec<BodyExpressionId> {
        match &self.expression_node(call).kind {
            BodyExpressionKind::Call { arguments, .. } | BodyExpressionKind::MethodCall { arguments, .. } => arguments.iter().map(|argument| argument.value).collect(),
            _ => Vec::new(),
        }
    }

    /// The slots of the call `call`, by position in `slots`, in the order they are evaluated (§3.2.17): one that no written argument
    /// binds (the receiver of a method) first, then the written arguments as written; a slot left out evaluates nothing and is last.
    pub(crate) fn evaluation_order(&self, call: BodyExpressionId, slots: &[Option<BodyExpressionId>]) -> Vec<usize> {
        let written = self.written_arguments(call);
        let mut order: Vec<usize> = (0..slots.len()).collect();
        order.sort_by_key(|slot| match slots[*slot] {
            Some(argument) => written.iter().position(|value| *value == argument).map_or(0, |position| position + 1),
            None => usize::MAX,
        });
        order
    }

    /// The values the call `expression` is given in the order written, the receiver of a method first: `x.f(a)` and `Tr::f(x, a)`
    /// alike (§3.7.8). Empty for any other expression.
    pub(crate) fn called_operands(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        match &self.expression_node(expression).kind {
            BodyExpressionKind::Call { arguments, .. } => arguments.iter().map(|argument| argument.value).collect(),
            BodyExpressionKind::MethodCall { receiver, arguments, .. } => std::iter::once(*receiver).chain(arguments.iter().map(|argument| argument.value)).collect(),
            _ => Vec::new(),
        }
    }

    /// `expression` without the parentheses around it.
    pub(crate) fn inside_parentheses(&self, mut expression: BodyExpressionId) -> BodyExpressionId {
        while let BodyExpressionKind::Parenthesized(inner) = self.expression_node(expression).kind {
            expression = inner;
        }
        expression
    }

    /// The expression `block` gives as its value: its last statement, when no `;` ends it.
    pub(crate) fn block_tail(&self, block: &BlockNode) -> Option<BodyExpressionId> {
        match self.statement_node(*block.statements.last()?).kind {
            BodyStatementKind::Expression { expression, semi: false } => Some(expression),
            _ => None,
        }
    }
}

impl BodyWalk<'_> {
    /// The expressions the value of `expression` is one of, one step down: what the parentheses hold, the tail of a block, the arms of
    /// a choice and the value of each `break` of a `loop` (§1.8.10). None for an expression that makes its value itself, and for an
    /// `if` with no `else`, whose value is `()`.
    pub(crate) fn value_sources(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        let design = self.design();
        match &design.expression_node(expression).kind {
            BodyExpressionKind::Parenthesized(inner) => vec![*inner],
            BodyExpressionKind::Block(block) => design.block_tail(block).into_iter().collect(),
            BodyExpressionKind::If { then, else_: Some(otherwise), .. } => design.block_tail(then).into_iter().chain([*otherwise]).collect(),
            BodyExpressionKind::Match { arms, .. } => arms.iter().map(|arm| arm.body).collect(),
            BodyExpressionKind::Loop { body } => self.breaks_of_loop(body),
            _ => Vec::new(),
        }
    }

    /// The operands of `expression` in the order they run. The code a choice, a loop, a block or a closure holds is no operand:
    /// it runs when it is chosen, once per pass, as its own statements or when it is called, and the right side of `&&` and `||` is
    /// such a closure (Appendix H.10). An assignment runs its right side before what finds its place. Each is given without the
    /// parentheses around it.
    pub(crate) fn operands(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        self.written_operands(expression).into_iter().map(|operand| self.design().inside_parentheses(operand)).collect()
    }

    /// [`Self::operands`] as they are written.
    fn written_operands(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        let kind = &self.design().expression_node(expression).kind;
        match kind {
            BodyExpressionKind::If { condition, .. } => vec![self.tested(*condition)],
            BodyExpressionKind::Match { scrutinee, .. } => vec![*scrutinee],
            BodyExpressionKind::For { iter, .. } => vec![*iter],
            BodyExpressionKind::Binary { op: BinaryOperator::And | BinaryOperator::Or, left, .. } => vec![*left],
            BodyExpressionKind::Assign { left, right, .. } => {
                let mut operands = vec![*right];
                self.place_operands(*left, &mut operands);
                operands
            }
            // a callee written as a name runs nothing
            BodyExpressionKind::Call { callee, .. } if matches!(self.design().expression_node(*callee).kind, BodyExpressionKind::Path(_)) => self.expression_children(kind).split_off(1),
            BodyExpressionKind::Block(_) | BodyExpressionKind::Loop { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::Closure { .. } => Vec::new(),
            _ => self.expression_children(kind),
        }
    }

    /// The value the condition `condition` tests: the subject of a `let`, else the condition.
    pub(crate) fn tested(&self, condition: BodyExpressionId) -> BodyExpressionId {
        let mut at = condition;
        loop {
            match &self.design().expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) => at = *inner,
                BodyExpressionKind::Let { expression, .. } => return *expression,
                _ => return condition,
            }
        }
    }

    /// Adds to `operands` what runs to find the place `place`: the index of each element on its path, the outermost aggregate first.
    fn place_operands(&self, place: BodyExpressionId, operands: &mut Vec<BodyExpressionId>) {
        let mut indexes = Vec::new();
        let mut at = place;
        loop {
            match &self.design().expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Field { expression: inner, .. } => at = *inner,
                BodyExpressionKind::Index { expression, index } => {
                    indexes.push(*index);
                    at = *expression;
                }
                _ => break,
            }
        }
        operands.extend(indexes.into_iter().rev());
    }

    /// Whether running `expression` may leave the loop around it: a `break` or a `continue` of no loop inside it.
    pub(crate) fn leaves_a_loop(&self, expression: BodyExpressionId) -> bool {
        self.holds_an_exit(expression, false)
    }

    /// Whether running `expression` may leave the code around it: a `return`, a `break` or a `continue` of nothing inside it.
    pub(crate) fn leaves(&self, expression: BodyExpressionId) -> bool {
        self.holds_an_exit(expression, true)
    }

    /// Whether `expression` holds a `break` or a `continue` of a loop outside it or, when `returns` asks, a `return`. The exits of a
    /// closure are its own, those of the right side of `&&` and `||`
    /// too. The condition of a `while` and the sequence of a `for` stand outside their loop (§1.8.10).
    fn holds_an_exit(&self, expression: BodyExpressionId, returns: bool) -> bool {
        let mut open = vec![(expression, false)];
        while let Some((at, in_loop)) = open.pop() {
            let kind = &self.design().expression_node(at).kind;
            let children = match kind {
                BodyExpressionKind::Return(_) if returns => return true,
                BodyExpressionKind::Break(_) | BodyExpressionKind::Continue if !in_loop => return true,
                BodyExpressionKind::Closure { .. } => Vec::new(),
                BodyExpressionKind::Binary { op: BinaryOperator::And | BinaryOperator::Or, left, .. } => vec![*left],
                _ => self.expression_children(kind),
            };
            let outside = match kind {
                BodyExpressionKind::For { iter: outside, .. } | BodyExpressionKind::While { condition: outside, .. } => Some(*outside),
                _ => None,
            };
            let loops = matches!(kind, BodyExpressionKind::For { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. });
            open.extend(children.into_iter().map(|child| (child, in_loop || (loops && Some(child) != outside))));
        }
        false
    }

    /// What runs once `expression` does, whatever it chooses: its operands, and for a `while` what its condition tests first.
    pub(crate) fn run_first(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        match self.design().expression_node(expression).kind {
            BodyExpressionKind::While { condition, .. } => vec![self.design().inside_parentheses(self.tested(condition))],
            _ => self.operands(expression),
        }
    }

    /// Whether an operand of `expression` is written as an exit, so `expression` never gives its value: it is its operands up to that one.
    pub(crate) fn an_operand_leaves(&self, expression: BodyExpressionId) -> bool {
        self.run_first(expression).into_iter().any(|operand| self.always_leaves(operand))
    }

    /// Whether `expression` is written as an exit: a `return`, a `break` or a `continue`, a block that runs one, a choice each of
    /// whose arms is one, or a form one of whose operands is.
    pub(crate) fn always_leaves(&self, expression: BodyExpressionId) -> bool {
        let written = match &self.design().expression_node(expression).kind {
            BodyExpressionKind::Return(_) | BodyExpressionKind::Break(_) | BodyExpressionKind::Continue => true,
            BodyExpressionKind::Block(block) => self.block_always_leaves(block),
            BodyExpressionKind::If { then, else_: Some(otherwise), .. } => self.block_always_leaves(then) && self.always_leaves(*otherwise),
            BodyExpressionKind::Match { arms, .. } => !arms.is_empty() && arms.iter().all(|arm| self.always_leaves(arm.body)),
            _ => false,
        };
        written || Stack::deep(|| self.an_operand_leaves(expression))
    }

    /// Whether a statement of `block` is written as an exit.
    fn block_always_leaves(&self, block: &BlockNode) -> bool {
        block.statements.iter().any(|statement| self.statement_always_leaves(*statement))
    }

    /// Whether a value the statement `statement` reads is written as an exit, so nothing after it in its block runs.
    pub(crate) fn statement_always_leaves(&self, statement: BodyStatementId) -> bool {
        match self.design().statement_node(statement).kind {
            BodyStatementKind::Expression { expression: value, .. } | BodyStatementKind::Let { initial_value: Some(value), .. } | BodyStatementKind::Contribution { right: value, .. } => self.always_leaves(value),
            BodyStatementKind::Commit { value, after, .. } => std::iter::once(value).chain(after).any(|value| self.always_leaves(value)),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::pom::{BodyExpressionId, BodyWalk, DeclarationId, DeclarationKind, Design};

    /// Reads the value sources of an expression as their texts.
    struct ValueSources;

    impl ValueSources {
        /// The value sources of the expression `value`, the tail of a function `f(c: bool, x: f64, y: f64)`, in the order written.
        fn written(value: &str) -> Vec<String> {
            let source = format!("fn f(c: bool, x: f64, y: f64) -> f64 {{ {value} }}\n");
            let design = Design::builder().source("top.msl", source.clone()).build();
            let mut found = BodyWalk::new(&design).value_sources(Self::tail(&design));
            found.sort_by_key(|at| design.expression_node(*at).span.start);
            found.into_iter().map(|at| source[design.expression_node(at).span.range()].to_string()).collect()
        }

        /// The tail of the body of the function of `design`.
        fn tail(design: &Design) -> BodyExpressionId {
            let body = (0..design.declaration_count() as u32).map(DeclarationId).filter(|declaration| !design.is_declared_in_std(*declaration)).find_map(|declaration| match &design.declaration_data(declaration).kind {
                DeclarationKind::Fn(written) => written.body.clone(),
                _ => None,
            });
            design.block_tail(&body.expect("a function with a body")).expect("a body that ends with its value")
        }
    }

    #[test]
    fn the_value_sources_of_each_form_are_one_step_down() {
        assert_eq!(ValueSources::written("(x)"), ["x"]);
        assert_eq!(ValueSources::written("{ y; x }"), ["x"]);
        assert_eq!(ValueSources::written("if c { y; x } else { y }"), ["x", "{ y }"]);
        assert_eq!(ValueSources::written("match c { true => (x), false => y }"), ["(x)", "y"]);
        assert_eq!(ValueSources::written("((x))"), ["(x)"]);
    }

    #[test]
    fn the_value_sources_of_a_loop_are_the_values_of_its_own_breaks() {
        // a `break` of a loop inside it, and the one of a loop in a closure, give their value to that loop
        assert_eq!(ValueSources::written("loop { if c { break x; } let inner = loop { break 1.0; }; let g = |z: f64| loop { break z; }; break (y); }"), ["x", "(y)"]);
        assert!(ValueSources::written("loop { }").is_empty());
    }

    #[test]
    fn an_expression_that_makes_its_value_has_no_value_source() {
        for value in ["x", "x + y", "f(c, x, y)", "if c { x }", "{ x; }", "while c { x }"] {
            assert!(ValueSources::written(value).is_empty(), "{value}");
        }
    }
    #[test]
    fn a_name_in_parentheses_names_what_the_name_does() {
        for (value, itself) in [("x", true), ("(x)", false), ("((x))", false)] {
            let source = format!("fn f(x: f64) -> f64 {{ {value} }}\n");
            let design = Design::builder().source("top.msl", source).build();
            let tail = ValueSources::tail(&design);
            let named = design.named_by(tail).expect("a name");
            assert_eq!(design.declaration_data(named).name.as_ref().map(|name| name.text.as_str()), Some("x"), "{value}");
            // a walk over every expression asks the path itself, so a name in parentheses is met once
            assert_eq!(design.path_declaration(tail), itself.then_some(named), "{value}");
        }
        let design = Design::builder().source("top.msl", "fn f(x: f64) -> f64 { x + 1.0 }\n").build();
        assert_eq!(design.named_by(ValueSources::tail(&design)), None);
    }
}
