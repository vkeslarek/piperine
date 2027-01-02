//! What a function reaches: the functions it calls or takes as a value, and what they read of the environment.

use std::collections::BTreeSet;

use crate::ids::{ExpressionId, FunctionId};
use crate::model::{Expression, Ir, ValueEnvironment};

impl Ir {
    /// `function` and every function it calls, takes as a value or resolves a net by, through any number of calls, each once.
    pub fn reached_functions(&self, function: FunctionId) -> Vec<FunctionId> {
        let mut seen = BTreeSet::new();
        let mut reached = Vec::new();
        let mut functions = vec![function];
        while let Some(function) = functions.pop() {
            if !seen.insert(function.index()) {
                continue;
            }
            reached.push(function);
            for e in self.function_expressions(function) {
                match self.expression(e) {
                    Expression::Call { function, .. } | Expression::FunctionRef(function) => functions.push(*function),
                    Expression::Resolve { by_count, .. } => functions.extend(by_count.iter().copied()),
                    _ => {}
                }
            }
        }
        reached
    }

    /// The environment reads of `function`, its own and those of every function it reaches.
    pub fn environment_reads(&self, function: FunctionId) -> BTreeSet<ValueEnvironment> {
        self.reached_functions(function)
            .into_iter()
            .flat_map(|function| self.function_expressions(function))
            .filter_map(|e| match self.expression(e) {
                Expression::Environment(environment) => Some(*environment),
                _ => None,
            })
            .collect()
    }

    /// Every expression of the body of `function`, those of its statements among them, a callee's aside.
    fn function_expressions(&self, function: FunctionId) -> Vec<ExpressionId> {
        let mut found = Vec::new();
        let mut open = vec![self.function(function).body()];
        let mut seen = BTreeSet::new();
        while let Some(e) = open.pop() {
            if !seen.insert(e) {
                continue;
            }
            found.push(e);
            let kind = self.expression(e);
            open.extend(kind.operands());
            open.extend(kind.statements().iter().flat_map(|statement| self.statement(*statement).operands()));
        }
        found
    }
}
