//! What an expression reads when its value is constant during an analysis: parameters and the session temperature alone,
//! through forms that cannot fault. Whoever evaluates such an expression apart from where the source wrote it (the
//! promised least delay of a commit, ABI §7.5) gets the value the source computes there.

use std::collections::BTreeSet;

use crate::ids::{ExpressionId, StatementId};
use crate::model::{Expression, Ir, Statement, ValueEnvironment};

/// What a constant expression reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConstantReads {
    /// The params, by index.
    pub params: BTreeSet<u32>,
    /// Whether the session temperature is read.
    pub temperature: bool,
}

impl Ir {
    /// What `expression` reads, when its value depends on nothing but params and the session temperature and evaluating it
    /// anywhere can fault nowhere. `None` for one that reads anything else (a carrier, a potential, the time, a local of
    /// the code around it), that could fault, or that holds a form not judged here.
    pub fn constant_reads(&self, expression: ExpressionId) -> Option<ConstantReads> {
        if self.moved_expression_can_fault(expression) {
            return None;
        }
        let mut reads = ConstantReads::default();
        // each expression with whether it stands in a function's body, where a local is the function's own
        let mut open = vec![(expression, false)];
        let mut seen = BTreeSet::new();
        while let Some((at, in_function)) = open.pop() {
            if !seen.insert((at, in_function)) {
                continue;
            }
            match self.expression(at) {
                Expression::Param(param) => {
                    reads.params.insert(*param);
                }
                Expression::Environment(ValueEnvironment::Temperature) => reads.temperature = true,
                Expression::Local(_) if in_function => {}
                Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) => {}
                form @ (Expression::Unary { .. }
                | Expression::Binary { .. }
                | Expression::If { .. }
                | Expression::Cast { .. }
                | Expression::Method { .. }
                | Expression::Tuple(_)
                | Expression::Array(_)
                | Expression::ArrayRepeat { .. }
                | Expression::StructOf { .. }
                | Expression::VariantOf { .. }
                | Expression::Field { .. }
                | Expression::Length(_)
                | Expression::IsVariant { .. }) => open.extend(form.operands().into_iter().map(|operand| (operand, in_function))),
                Expression::Call { function, arguments } => {
                    open.extend(arguments.iter().map(|argument| (*argument, in_function)));
                    open.push((self.function(*function).body(), true));
                }
                Expression::Block { statements, value } if in_function => {
                    open.extend(value.iter().map(|value| (*value, true)));
                    open.extend(self.operands_of(statements).map(|operand| (operand, true)));
                }
                _ => return None,
            }
        }
        Some(reads)
    }

    /// The expressions the statements `statements` evaluate.
    fn operands_of<'a>(&'a self, statements: &'a [StatementId]) -> impl Iterator<Item = ExpressionId> + 'a {
        statements.iter().flat_map(|statement| Statement::operands(self.statement(*statement)))
    }
}
