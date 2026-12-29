//! `ExpressionShapes`: what an expression of the `Ir` says, written out apart from where its nodes and local slots sit, so that
//! two expressions written once each (a param a `for` or an alias card places in every instance) are told to be one. Two
//! expressions of one shape number read the same params of their body and give the same value from them.

use std::collections::HashMap;
use std::fmt::Write;

use piperine_ir::{Expression, ExpressionId, FunctionId, Ir, Local, Statement, StatementId};

/// The shapes met so far: a function is compared by its shape too, for the value of a placement that binds a local is
/// computed by a function of its own.
pub(crate) struct ExpressionShapes<'a> {
    /// The design.
    ir: &'a Ir,
    /// The number of each shape, by the text that writes it.
    numbers: HashMap<String, u32>,
    /// The shape number of each function written so far; `None` while it is being written (a call of a cycle).
    functions: HashMap<FunctionId, Option<u32>>,
}

/// One shape being written: the arena it sits in and the nodes and locals met so far, numbered in the order met.
struct ShapeText<'s> {
    /// The local slots the expression's local indices name.
    locals: &'s [Local],
    /// What is written.
    text: String,
    /// The place in the order met of each node written.
    nodes: HashMap<ExpressionId, usize>,
    /// The number in the order met of each local slot.
    slots: HashMap<u32, u32>,
}

impl ShapeText<'_> {
    /// Nothing written yet, over `locals`.
    fn over(locals: &[Local]) -> ShapeText<'_> {
        ShapeText { locals, text: String::new(), nodes: HashMap::new(), slots: HashMap::new() }
    }

    /// The number of the local slot `index`; its type is written where it is first met.
    fn slot(&mut self, index: u32) -> u32 {
        if let Some(number) = self.slots.get(&index) {
            return *number;
        }
        let number = self.slots.len() as u32;
        self.slots.insert(index, number);
        let local = self.locals.get(index as usize).map(|local| (&local.value_type, local.mutable));
        let _ = write!(self.text, "local {number}: {local:?};");
        number
    }
}

impl<'a> ExpressionShapes<'a> {
    /// No shape met yet.
    pub(crate) fn of(ir: &'a Ir) -> ExpressionShapes<'a> {
        ExpressionShapes { ir, numbers: HashMap::new(), functions: HashMap::new() }
    }

    /// The number of the shape of `expression`, whose local indices name slots of `locals`.
    pub(crate) fn expression(&mut self, expression: ExpressionId, locals: &[Local]) -> u32 {
        let mut shape = ShapeText::over(locals);
        self.write_expression(&mut shape, expression);
        self.number(shape.text)
    }

    /// The number of the shape `text` writes.
    fn number(&mut self, text: String) -> u32 {
        let next = self.numbers.len() as u32;
        *self.numbers.entry(text).or_insert(next)
    }

    /// Writes into `shape` what stands for the callee `function`: its shape, or itself while its own shape is being
    /// written.
    fn write_callee(&mut self, shape: &mut ShapeText<'_>, function: FunctionId) {
        let number = match self.functions.get(&function) {
            Some(number) => *number,
            None => {
                self.functions.insert(function, None);
                let number = self.function(function);
                self.functions.insert(function, Some(number));
                Some(number)
            }
        };
        let _ = match number {
            Some(number) => write!(shape.text, "callee {number};"),
            None => write!(shape.text, "callee on a cycle {};", function.index()),
        };
    }

    /// The number of the shape of `function`: its params, locals, result and body.
    fn function(&mut self, function: FunctionId) -> u32 {
        let function = self.ir.function(function);
        let mut shape = ShapeText::over(function.locals());
        for slot in 0..function.params().len() as u32 {
            shape.slot(slot);
        }
        let _ = write!(shape.text, "function of {} to {:?} tangent of {:?};", function.params().len(), function.return_type(), function.tangent_of());
        self.write_expression(&mut shape, function.body());
        self.number(shape.text)
    }

    /// Writes `id`: its statements and operands, then its own form with every id in it blanked.
    fn write_expression(&mut self, shape: &mut ShapeText<'_>, id: ExpressionId) {
        if let Some(place) = shape.nodes.get(&id) {
            let _ = write!(shape.text, "node {place};");
            return;
        }
        shape.nodes.insert(id, shape.nodes.len());
        let form = self.ir.expression(id);
        let (operands, statements) = (form.operands(), form.statements());
        for statement in statements {
            self.write_statement(shape, *statement);
        }
        for operand in &operands {
            self.write_expression(shape, *operand);
        }
        // `with_operands` is `None` only for another count than the form's own, which this is
        let blanked = form.with_operands(&vec![ExpressionId(0); operands.len()]).unwrap_or_else(|| form.clone());
        let mut blanked = blanked.with_statements(vec![StatementId(0); statements.len()]);
        match &mut blanked {
            Expression::Local(local) => *local = shape.slot(*local),
            Expression::ForRange { local, .. } => *local = shape.slot(*local),
            Expression::Closure { params, .. } => params.iter_mut().for_each(|param| *param = shape.slot(*param)),
            Expression::Dispatch { arms, .. } => arms.iter_mut().flat_map(|arm| arm.environment.iter_mut()).for_each(|local| *local = shape.slot(*local)),
            Expression::Call { function, .. } | Expression::FunctionRef(function) => {
                self.write_callee(shape, *function);
                *function = FunctionId(0);
            }
            _ => {}
        }
        let _ = write!(shape.text, "{blanked:?}: {:?};", self.ir.expression_type(id));
    }

    /// Writes `id`: its operands, then its own form with every id in it blanked.
    fn write_statement(&mut self, shape: &mut ShapeText<'_>, id: StatementId) {
        let mut blanked = self.ir.statement(id).clone();
        for operand in self.ir.statement(id).operands() {
            self.write_expression(shape, operand);
        }
        blanked.operands_mut().into_iter().for_each(|operand| *operand = ExpressionId(0));
        match &mut blanked {
            Statement::Let { local, .. } => *local = shape.slot(*local),
            Statement::Assign { place, .. } => place.local = shape.slot(place.local),
            _ => {}
        }
        let _ = write!(shape.text, "{blanked:?};");
    }
}
