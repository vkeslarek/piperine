//! What code moved out of its place can fault with ([`Ir::moved_statement_can_fault`]): the field of a variant is read under the
//! test of its variant, for a pattern makes both, so where the code stands the read raises nothing (`fault_reach`); moved without
//! that test, it reads whichever variant the value holds. The search follows the tests inside the code moved and finds a read
//! none of them holds for.

use std::collections::{BTreeMap, BTreeSet};

use crate::ids::{ExpressionId, FunctionId, StatementId};
use crate::model::{BinaryOp, Expression, Ir, ModelTypeKind, UnaryOp, ValueType};

/// One step of the way to a place an enum value is read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum VariantPlaceStep {
    /// A local.
    Local(u32),
    /// A param.
    Param(u32),
    /// A field of a struct or a tuple.
    Field(u32),
    /// A field of a variant: the variant, then the field.
    Payload(u32, u32),
}

/// What the tests around a piece of code say: the variants the value at each place tested may be.
#[derive(Clone, Debug, Default)]
struct KnownVariants(BTreeMap<Vec<VariantPlaceStep>, BTreeSet<u32>>);

impl KnownVariants {
    /// The place `e` reads, from its root; `None` for a value computed where it is read.
    fn place(ir: &Ir, e: ExpressionId) -> Option<Vec<VariantPlaceStep>> {
        let (base, step) = match ir.expression(e) {
            Expression::Local(local) => return Some(vec![VariantPlaceStep::Local(*local)]),
            Expression::Param(param) => return Some(vec![VariantPlaceStep::Param(*param)]),
            Expression::Field { expression, index } => (*expression, VariantPlaceStep::Field(*index)),
            Expression::VariantField { expression, variant, field } => (*expression, VariantPlaceStep::Payload(*variant, *field)),
            _ => return None,
        };
        let mut place = Self::place(ir, base)?;
        place.push(step);
        Some(place)
    }

    /// The variants the enum value `e` may be; none for a value of another type.
    fn possible(&self, ir: &Ir, e: ExpressionId) -> BTreeSet<u32> {
        if let Some(known) = Self::place(ir, e).and_then(|place| self.0.get(&place)) {
            return known.clone();
        }
        match ir.expression_type(e) {
            ValueType::Enum(id) => match &ir.type_data(*id).kind {
                ModelTypeKind::Enum { variants, .. } => (0u32..).zip(variants).map(|(variant, _)| variant).collect(),
                ModelTypeKind::Struct { .. } => BTreeSet::new(),
            },
            _ => BTreeSet::new(),
        }
    }

    /// Whether the enum value `e` is variant `variant` and no other.
    fn holds(&self, ir: &Ir, e: ExpressionId, variant: u32) -> bool {
        self.possible(ir, e) == BTreeSet::from([variant])
    }

    /// What is known where `condition` was found to be `outcome`. A condition that says nothing of a variant adds nothing.
    fn when(&self, ir: &Ir, condition: ExpressionId, outcome: bool) -> KnownVariants {
        match ir.expression(condition) {
            Expression::IsVariant { expression, variant } => {
                let mut known = self.clone();
                if let Some(place) = Self::place(ir, *expression) {
                    let mut variants = self.possible(ir, *expression);
                    variants.retain(|possible| (possible == variant) == outcome);
                    known.0.insert(place, variants);
                }
                known
            }
            Expression::Unary { operator: UnaryOp::Not, expression } => self.when(ir, *expression, !outcome),
            Expression::Binary { operator: BinaryOp::And, left, right } if outcome => self.when(ir, *left, true).when(ir, *right, true),
            Expression::Binary { operator: BinaryOp::Or, left, right } if !outcome => self.when(ir, *left, false).when(ir, *right, false),
            _ => self.clone(),
        }
    }

    /// What is known in every pass of the loop `e`: nothing of what a pass writes.
    fn in_loop(&self, ir: &Ir, e: ExpressionId) -> KnownVariants {
        let mut known = self.clone();
        known.forget(&ir.written_locals(e));
        known
    }

    /// Drops what is known of the locals `written`.
    fn forget(&mut self, written: &[u32]) {
        self.0.retain(|place, _| !matches!(place.first(), Some(VariantPlaceStep::Local(local)) if written.contains(local)));
    }
}

/// The search for a field of a variant read under no test of it.
struct UntestedRead<'ir> {
    ir: &'ir Ir,
    /// The functions searched, each once: what one reads is under its own tests, whoever calls it.
    searched: BTreeSet<FunctionId>,
}

impl<'ir> UntestedRead<'ir> {
    /// A search over the code of `ir`.
    fn new(ir: &'ir Ir) -> Self {
        UntestedRead { ir, searched: BTreeSet::new() }
    }

    /// Whether `e`, evaluated where `known` holds, has such a read.
    fn found_in(&mut self, e: ExpressionId, known: &KnownVariants) -> bool {
        let ir = self.ir;
        let kind = ir.expression(e);
        match kind {
            Expression::VariantField { expression, variant, .. } => !known.holds(ir, *expression, *variant) || self.found_in(*expression, known),
            // making a closure runs none of its body, and a call of it can fault whatever it reads
            Expression::Closure { .. } => false,
            Expression::Call { function, arguments } => self.found_in_function(*function) || self.found_in_any(arguments, known),
            Expression::If { condition, then, otherwise } => {
                self.found_in(*condition, known) || self.found_in(*then, &known.when(ir, *condition, true)) || self.found_in(*otherwise, &known.when(ir, *condition, false))
            }
            Expression::Binary { operator: operator @ (BinaryOp::And | BinaryOp::Or), left, right } => {
                self.found_in(*left, known) || self.found_in(*right, &known.when(ir, *left, *operator == BinaryOp::And))
            }
            Expression::Block { statements, value } => {
                let mut after = known.clone();
                statements.iter().any(|statement| self.found_at(*statement, &mut after)) || value.is_some_and(|value| self.found_in(value, &after))
            }
            Expression::While { condition, body } => {
                let around = known.in_loop(ir, e);
                let mut inside = around.when(ir, *condition, true);
                self.found_in(*condition, &around) || body.iter().any(|statement| self.found_at(*statement, &mut inside))
            }
            Expression::Loop { .. } | Expression::ForRange { .. } => {
                let mut inside = known.in_loop(ir, e);
                self.found_in_any(&kind.operands(), known) || kind.statements().iter().any(|statement| self.found_at(*statement, &mut inside))
            }
            _ => self.found_in_any(&kind.operands(), known),
        }
    }

    /// Whether one of `parts`, each evaluated where `known` holds, has such a read.
    fn found_in_any(&mut self, parts: &[ExpressionId], known: &KnownVariants) -> bool {
        parts.iter().any(|part| self.found_in(*part, known))
    }

    /// Whether `statement` has such a read; `known` then holds after it. What it writes, anywhere in it, is known neither in it nor
    /// after it.
    fn found_at(&mut self, statement: StatementId, known: &mut KnownVariants) -> bool {
        let statement = self.ir.statement(statement);
        known.forget(&self.ir.locals_written_by(statement));
        self.found_in_any(&statement.operands(), known)
    }

    /// Whether the body of `function` has such a read.
    fn found_in_function(&mut self, function: FunctionId) -> bool {
        self.searched.insert(function) && self.found_in(self.ir.function(function).body(), &KnownVariants::default())
    }
}

impl Ir {
    /// Whether `statement`, run where nothing the code around it tests holds, can fault: what faults it where it stands
    /// ([`Ir::statement_can_fault`]), and a field of a variant read under a test that is not in it.
    pub fn moved_statement_can_fault(&self, statement: StatementId) -> bool {
        self.statement_can_fault(statement) || UntestedRead::new(self).found_at(statement, &mut KnownVariants::default())
    }

    /// Whether `expression`, evaluated where nothing the code around it tests holds, can fault
    /// ([`Ir::moved_statement_can_fault`]).
    pub fn moved_expression_can_fault(&self, expression: ExpressionId) -> bool {
        self.expression_can_fault(expression) || UntestedRead::new(self).found_in(expression, &KnownVariants::default())
    }
}
