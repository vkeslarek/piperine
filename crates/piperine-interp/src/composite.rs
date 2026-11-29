//! The forms of composite-values a body holds (R1): the interpreter is frozen at the M1 analog
//! subset, so [`Interpreter::new`](crate::Interpreter::new) names each of these forms and refuses
//! the design instead of running it wrong.

use std::collections::HashSet;

use piperine_ir::{Body, EventSource, Expression, ExpressionId, FunctionId, Statement, StatementId};

/// The composite-values forms one body evaluates, found by walking everything it evaluates: its
/// `analog` block, drives, events, reactions, `where` checks, derivative sites and child param
/// expressions, and every function those call or name.
pub(crate) struct CompositeForms<'a> {
    /// The body being walked.
    body: Body<'a>,
    /// The forms met so far, by their position in `CompositeForms::NAMES`.
    met: [bool; 32],
    /// The functions the body calls or names, in the order the walk first met them.
    reached: Vec<FunctionId>,
    /// The expressions the body evaluates, each once, in the order the walk first met them.
    expressions: Vec<ExpressionId>,
}

impl<'a> CompositeForms<'a> {
    /// The name of each form, in the order the refusal lists them.
    const NAMES: [&'static str; 32] = [
        "an assignment",
        "a loop",
        "a while loop",
        "a for loop",
        "break",
        "continue",
        "return",
        "a function value",
        "a call through a function value",
        "a tuple",
        "an array",
        "an array repeat",
        "a struct expression",
        "a variant expression",
        "a field read",
        "an element read",
        "a length read",
        "a variant test",
        "a variant field read",
        "an option pack",
        "an option part",
        "a default value",
        "a table model",
        "an element read of an array of carriers",
        "an element's previous value",
        "an element's changed()",
        "an element event",
        "an element or field commit",
        "an element or field definition",
        "a window of an array of carriers",
        "others() of a resolved carrier",
        "a resolve of drives",
    ];

    /// The forms `body` holds, each once, in a fixed order.
    pub(crate) fn of(body: Body<'a>) -> Vec<&'static str> {
        let mut forms = CompositeForms { body, met: [false; 32], reached: Vec::new(), expressions: Vec::new() };
        forms.walk();
        Self::NAMES.into_iter().zip(forms.met).filter_map(|(name, met)| met.then_some(name)).collect()
    }

    /// The functions `body` evaluates (called or named, transitively), each once.
    pub(crate) fn reached_functions(body: Body<'a>) -> Vec<FunctionId> {
        let mut forms = CompositeForms { body, met: [false; 32], reached: Vec::new(), expressions: Vec::new() };
        forms.walk();
        forms.reached
    }

    /// The expressions `body` evaluates (through the functions it calls too), each once.
    pub(crate) fn reached_expressions(body: Body<'a>) -> Vec<ExpressionId> {
        let mut forms = CompositeForms { body, met: [false; 32], reached: Vec::new(), expressions: Vec::new() };
        forms.walk();
        forms.expressions
    }

    /// Every statement and expression the body evaluates, each visited once.
    fn walk(&mut self) {
        let body = self.body;
        let mut stmts: Vec<StatementId> = body.analog().unwrap_or_default().to_vec();
        let mut exprs: Vec<ExpressionId> = body.params().iter().filter_map(|param| param.check).collect();
        for drive in body.drives() {
            exprs.extend([drive.value].into_iter().chain(drive.after));
            if drive.element.is_some() || !drive.path.is_empty() {
                self.met[28] = true;
            }
            exprs.extend(drive.path.iter().filter_map(|step| match step {
                piperine_ir::Projection::Index(index) => Some(*index),
                piperine_ir::Projection::Field(_) => None,
            }));
        }
        for event in body.events() {
            exprs.extend(event.guard);
            match event.source {
                EventSource::Cross { expression: e, ttol, etol } => exprs.extend([e].into_iter().chain(ttol).chain(etol)),
                EventSource::At(e) => exprs.push(e),
                EventSource::Changed(_) | EventSource::ParamChanged(_) | EventSource::Settle => {}
                // an element event: `on x[k].changed()`
                EventSource::ElementChanged { .. } => self.met[26] = true,
            }
        }
        stmts.extend(body.reactions().iter().flat_map(|reaction| reaction.statements.iter().copied()));
        exprs.extend(body.limits().iter().filter_map(|site| site.enabled));
        exprs.extend(body.derivatives().iter().flat_map(|site| [site.state].into_iter().chain(site.abstol)));
        for child in 0..body.children().len() {
            if body.child_windows(child).iter().any(Option::is_some) {
                self.met[29] = true;
            }
            exprs.extend(body.child_params(child).iter().filter_map(|(_, value)| match value {
                piperine_ir::ChildValue::Expression(e) => Some(*e),
                piperine_ir::ChildValue::Const(_) => None,
            }));
        }
        let ir = body.ir();
        let (mut seen_exprs, mut seen_stmts, mut seen_functions): (HashSet<ExpressionId>, HashSet<StatementId>, HashSet<_>) = Default::default();
        while !(stmts.is_empty() && exprs.is_empty()) {
            while let Some(id) = stmts.pop() {
                if !seen_stmts.insert(id) {
                    continue;
                }
                let stmt = ir.statement(id);
                if matches!(stmt, Statement::Assign { .. }) {
                    self.met[0] = true;
                }
                if matches!(stmt, Statement::Commit { target: Some(_), .. }) {
                    self.met[27] = true;
                }
                exprs.extend(stmt.operands());
            }
            let Some(id) = exprs.pop() else { continue };
            if !seen_exprs.insert(id) {
                continue;
            }
            self.expressions.push(id);
            let kind = ir.expression(id);
            if let Some(position) = Self::position(kind) {
                self.met[position] = true;
            }
            let called: Vec<FunctionId> = match kind {
                Expression::Call { function, .. } | Expression::FunctionRef(function) => vec![*function],
                Expression::Resolve { by_count, .. } => by_count.clone(),
                _ => Vec::new(),
            };
            for function in called {
                if seen_functions.insert(function) {
                    self.reached.push(function);
                    exprs.push(ir.function(function).body());
                }
            }
            exprs.extend(kind.operands());
            stmts.extend(kind.statements());
        }
    }

    /// The position in `NAMES` of the composite-values form `kind` is, `None` for any other.
    fn position(kind: &Expression) -> Option<usize> {
        match kind {
            Expression::Loop { .. } => Some(1),
            Expression::While { .. } => Some(2),
            Expression::ForRange { .. } => Some(3),
            Expression::Break(_) => Some(4),
            Expression::Continue => Some(5),
            Expression::Return(_) => Some(6),
            Expression::FunctionRef(_) => Some(7),
            Expression::CallValue { .. } => Some(8),
            Expression::Tuple(_) => Some(9),
            Expression::Array(_) => Some(10),
            Expression::ArrayRepeat { .. } => Some(11),
            Expression::StructOf { .. } => Some(12),
            Expression::VariantOf { .. } => Some(13),
            Expression::Field { .. } => Some(14),
            Expression::Index { .. } => Some(15),
            Expression::Length(_) => Some(16),
            Expression::IsVariant { .. } => Some(17),
            Expression::VariantField { .. } => Some(18),
            Expression::OptionPack { .. } => Some(19),
            Expression::OptionPart { .. } => Some(20),
            Expression::Default(_) => Some(21),
            // `table_model` and its slope (PI-10, T40): the interpreter does not run a table
            Expression::Table { .. } | Expression::TableSlope { .. } => Some(22),
            Expression::CarrierElement { .. } => Some(23),
            Expression::ElementPrevious { .. } => Some(24),
            Expression::ElementChanged { .. } => Some(25),
            Expression::Others(_) => Some(30),
            Expression::Resolve { .. } => Some(31),
            _ => None,
        }
    }
}
