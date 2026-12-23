//! A probe of a chosen node, `v(if q > 0.0 { a } else { b })` (§1.4.7, P2.3): reading a chosen node is a dispatch on the
//! selector, so it makes no structure and a param that selects stays settable. The dispatch itself is lowered with every
//! other probe of a chosen node (`node_choice.rs`).
//!
//! [`ProbeChoices`] is the one reader of which choices are only probed, for the checker (`types/stage/structural_sites.rs`)
//! and for the key params (`structural.rs`).

use std::collections::BTreeSet;

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, DeclarationKind, Design, PomResolution, ProbeRole};

/// The `if`s and `match`es of a design that choose the node a potential probe reads, written in the probe itself.
pub(crate) struct ProbeChoices<'d> {
    design: &'d Design,
    found: BTreeSet<BodyExpressionId>,
}

impl<'d> ProbeChoices<'d> {
    /// The probed choices of `design`; `is_derivative` tells a call of `ddx`, whose second argument names one unknown and
    /// is no read, like the target of a contribution.
    pub(crate) fn of(design: &'d Design, is_derivative: impl Fn(BodyExpressionId) -> bool) -> BTreeSet<BodyExpressionId> {
        let mut choices = ProbeChoices { design, found: BTreeSet::new() };
        let mut named = BTreeSet::new();
        for index in 0..design.statement_count() as u32 {
            if let BodyStatementKind::Contribution { left, .. } = &design.statement_node(BodyStatementId(index)).kind {
                named.insert(choices.peeled(*left));
            }
        }
        for index in 0..design.expression_count() as u32 {
            let call = BodyExpressionId(index);
            if let BodyExpressionKind::Call { arguments, .. } = &design.expression_node(call).kind
                && is_derivative(call)
                && let Some(unknown) = arguments.get(1)
            {
                named.insert(choices.peeled(unknown.value));
            }
        }
        for index in 0..design.expression_count() as u32 {
            let call = BodyExpressionId(index);
            let BodyExpressionKind::Call { callee, arguments, .. } = &design.expression_node(call).kind else { continue };
            // a function over a carrier reads the past of each node an arm names, as a probe reads its potential
            for carrier in design.carrier_arguments(call) {
                choices.collect(carrier);
            }
            if named.contains(&call) || !choices.is_potential(*callee) {
                continue;
            }
            for argument in arguments {
                choices.collect(argument.value);
            }
        }
        choices.found
    }

    /// Whether `callee` names a potential probe.
    fn is_potential(&self, callee: BodyExpressionId) -> bool {
        let BodyExpressionKind::Path(path) = &self.design.expression_node(callee).kind else { return false };
        let resolution = self.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |segment| segment.resolution);
        self.design.probe_role(resolution) == Some(ProbeRole::Potential)
    }

    /// `expression` with the parentheses around it removed.
    fn peeled(&self, expression: BodyExpressionId) -> BodyExpressionId {
        match &self.design.expression_node(expression).kind {
            BodyExpressionKind::Parenthesized(inner) => self.peeled(*inner),
            _ => expression,
        }
    }

    /// Adds the choices `operand` is made of that dispatch: itself, and those its arms result in. One that does not
    /// dispatch is left, with what its arms hold, to fold at elaboration.
    fn collect(&mut self, operand: BodyExpressionId) {
        let operand = self.peeled(operand);
        match &self.design.expression_node(operand).kind {
            BodyExpressionKind::If { then, else_, .. } if self.dispatches(operand) => {
                self.found.insert(operand);
                let results: Vec<BodyExpressionId> = self.result_of(&then.statements).into_iter().chain(*else_).collect();
                for result in results {
                    self.collect(result);
                }
            }
            BodyExpressionKind::Match { arms, .. } if self.dispatches(operand) => {
                self.found.insert(operand);
                for arm in arms {
                    self.collect(arm.body);
                }
            }
            BodyExpressionKind::Block(block) => {
                if let [only] = block.statements.as_slice()
                    && let Some(result) = self.result_of(std::slice::from_ref(only))
                {
                    self.collect(result);
                }
            }
            _ => {}
        }
    }

    /// Whether the probe of `choice` can select in the run: an `if` with an `else` and a block that holds its node alone, or a
    /// `match` with no guard, whose condition or scrutinee is made of literals, params and constants. A condition that reads a
    /// `let`, a generation index or a function folds at elaboration instead (§1.4.7).
    fn dispatches(&self, choice: BodyExpressionId) -> bool {
        match &self.design.expression_node(choice).kind {
            BodyExpressionKind::If { condition, then, else_: Some(_) } => self.reads_only_values(*condition) && then.statements.len() == 1 && self.result_of(&then.statements).is_some(),
            BodyExpressionKind::Match { scrutinee, arms } => self.reads_only_values(*scrutinee) && !arms.is_empty() && arms.iter().all(|arm| arm.guard.is_none()),
            _ => false,
        }
    }

    /// Whether `expression` is made of literals, params and constants by operators and casts, through the `let`s of a module
    /// body it reads.
    fn reads_only_values(&self, expression: BodyExpressionId) -> bool {
        self.reads_values_through(expression, 0)
    }

    /// [`Self::reads_only_values`], `lets` module-body `let`s deep; a chain of more than 64, a cycle among them, is not
    /// followed.
    fn reads_values_through(&self, expression: BodyExpressionId, lets: usize) -> bool {
        if lets > 64 {
            return false;
        }
        match &self.design.expression_node(expression).kind {
            BodyExpressionKind::Literal(_) => true,
            BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Cast { expression: inner, .. } | BodyExpressionKind::Unary { expression: inner, .. } => self.reads_values_through(*inner, lets),
            BodyExpressionKind::Binary { left, right, .. } => self.reads_values_through(*left, lets) && self.reads_values_through(*right, lets),
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(read)) = self.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return false };
                let data = self.design.declaration_data(read);
                match &data.kind {
                    DeclarationKind::Param(_) | DeclarationKind::Const(_) | DeclarationKind::Variant(_) => true,
                    DeclarationKind::Binding(_) => crate::elaboration::constants::ConstEval::body_let_value(self.design, read).is_some_and(|value| self.reads_values_through(value, lets + 1)),
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// The expression a block of `statements` results in.
    fn result_of(&self, statements: &[BodyStatementId]) -> Option<BodyExpressionId> {
        match &self.design.statement_node(*statements.last()?).kind {
            BodyStatementKind::Expression { expression, semi: false } => Some(*expression),
            _ => None,
        }
    }
}
